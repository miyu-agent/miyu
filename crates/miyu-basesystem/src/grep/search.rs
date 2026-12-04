//! 照正则搜（施工 4-4 下）：和 ripgrep 同一套库。正则照 ripgrep 的写法、不跨行；二进制文件跳过；带 BOM 的
//! UTF-16 照认；读不了的文件跳过，ripgrep 也是这样。每个文件照「安全地打开」开（施工 4-9 再补二）：不是普通文件的
//! （例如没人写的 FIFO）打开时不卡住，当打不开跳过。

use std::io;
use std::path::{Path, PathBuf};

use miyu_fs::open_file;

use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkMatch};

use miyu_tool::Stop;

use super::Page;
use super::clip::{self, LINE_BYTES};
use super::collect::{Collect, Quota};
use crate::common::OUTPUT_BYTES;

/// 认好的正则。`ignore_case` 是不分大小写。
///
/// # Errors
///
/// 写法不对：交回说哪里不对的那一句。
pub(super) fn matcher(pattern: &str, ignore_case: bool) -> Result<RegexMatcher, String> {
    RegexMatcherBuilder::new()
        .case_insensitive(ignore_case)
        .line_terminator(Some(b'\n'))
        .build(pattern)
        .map_err(|error| last_line(&error.to_string()))
}

/// 正则的报错有好几行（原文、指着哪里的 `^`、`error: …`），留最后说哪里不对的那一句。
fn last_line(error: &str) -> String {
    let last = error
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(error);
    last.strip_prefix("error: ").unwrap_or(last).to_string()
}

/// 只看匹配的行的搜法：只列文件、数个数用。二进制的碰到 NUL 就不往下搜了；BOM 已经由 [`clip::clipped`] 认过、解过。
pub(super) fn searcher() -> Searcher {
    builder().build()
}

/// 库自己带前文时，缓冲最多多大（施工 AUD-9）：库要把前文那几行留在缓冲里，前文行数乘一行多长没有上限（一行最多 1 MiB，
/// `context` 写一万就是 10 GB）。平常的代码、日志一行几十个字节，`context` 写到一万也只要几百 KB，用不到上限。
const CONTEXT_HEAP: usize = 8 << 20;

/// 带前后行的搜法：库自己带，缓冲到了 [`CONTEXT_HEAP`] 报错。
fn context_searcher(page: Page) -> Searcher {
    let mut builder = builder();
    builder
        .before_context(page.before)
        .after_context(page.after)
        .heap_limit(Some(CONTEXT_HEAP));
    builder.build()
}

/// 前文装不下时的搜法（施工 AUD-9）：库照 passthru 一行一行交，前后各带几行由 [`Collect`] 自己数，缓冲只装当前这一行。
/// 一行一行过正则、每一行都拷一份，整份搜下来比库自己带慢几倍（256 MB 的日志 0.1 秒变 0.5 秒），所以只在装不下的文件上用。
fn line_by_line_searcher() -> Searcher {
    let mut builder = builder();
    builder.passthru(true);
    builder.build()
}

fn builder() -> SearcherBuilder {
    let mut builder = SearcherBuilder::new();
    builder
        .binary_detection(BinaryDetection::quit(b'\x00'))
        .bom_sniffing(false)
        .line_number(true);
    builder
}

/// 文件 `file` 里有没有匹配（二进制的、读不了的算没有）。`searcher` 照 [`searcher`] 造，几个文件共用一个。
pub(super) fn matches(searcher: &mut Searcher, matcher: &RegexMatcher, file: &Path) -> bool {
    let mut sink = First::default();
    search(searcher, matcher, file, &mut sink) && sink.found && !sink.binary
}

/// 文件 `file` 里有几行匹配；没有的、二进制的、读不了的交回 `None`。`searcher` 同 [`matches()`]。
pub(super) fn count(searcher: &mut Searcher, matcher: &RegexMatcher, file: &Path) -> Option<u64> {
    let mut sink = Count::default();
    let ok = search(searcher, matcher, file, &mut sink);
    (ok && sink.lines > 0 && !sink.binary).then_some(sink.lines)
}

/// 一个文件里搜到的：`offset` 跳过的匹配有几处，收下的匹配的行和前后带出来的行，照行号先后。
#[derive(Debug)]
pub(super) struct Found {
    pub(super) path: PathBuf,
    pub(super) skipped: usize,
    pub(super) lines: Vec<Line>,
}

/// 照先后搜下来的：每个有匹配的文件，和是不是收满了 64 KiB 停下的（后面可能还有）。
#[derive(Debug)]
pub(super) struct Collected {
    pub(super) found: Vec<Found>,
    pub(super) cut: bool,
}

/// 搜到的一行。
#[derive(Debug)]
pub(super) struct Line {
    /// 行号，从 1 数起。
    pub(super) number: u64,
    /// 这一行的字，去掉了行尾；最长 `LINE_CHARS` 个字，多的截掉、补一个 `…`。收下来时就截，一行几百 KB 的
    /// 压缩过的代码不占着内存。
    pub(super) text: String,
    /// 是匹配的那一行；不是就是前后带出来的。
    pub(super) matched: bool,
}

/// 照先后搜 `files`：跳过 `page.offset` 处匹配，再收 `matches` 处，前后各带 `page` 说的那么多行；收下的字一共到了
/// [`OUTPUT_BYTES`] 就停（施工 AUD-9）。
pub(super) fn lines(
    matcher: &RegexMatcher,
    files: &[PathBuf],
    page: Page,
    matches: usize,
    stop: &Stop,
) -> Collected {
    let mut searcher = context_searcher(page);
    let mut fallback = None;
    let mut quota = Quota {
        skip: page.offset,
        matches,
        room: OUTPUT_BYTES,
    };
    let mut found = Vec::new();
    let mut cut = false;
    for file in files {
        if quota.matches == 0 || cut || stop.stopped() {
            break;
        }
        let mut sink = Collect::new(quota, page.before, page.after);
        let mut searched = search(&mut searcher, matcher, file, &mut sink);
        if !searched && page.before > 0 {
            // 前文那几行装不下缓冲（多半是行很长），或者读的时候出了错：一行一行再搜一遍，还不成的当读不了。
            let slow = fallback.get_or_insert_with(line_by_line_searcher);
            sink = Collect::new(quota, page.before, page.after);
            searched = search(slow, matcher, file, &mut sink);
        }
        if !searched || sink.binary {
            continue;
        }
        quota = sink.left();
        cut = sink.cut;
        if sink.skipped + sink.matches > 0 {
            found.push(Found {
                path: file.clone(),
                skipped: sink.skipped,
                lines: sink.lines,
            });
        }
    }
    Collected { found, cut }
}

/// 搜一个文件：照「安全地打开」开，再交给搜的那一套库。打不开、不是普通文件、读不了的，当没搜到。
fn search(
    searcher: &mut Searcher,
    matcher: &RegexMatcher,
    path: &Path,
    sink: impl Sink<Error = io::Error>,
) -> bool {
    match open_file(path) {
        Ok(file) => searcher
            .search_reader(matcher, clip::clipped(file, LINE_BYTES), sink)
            .is_ok(),
        Err(_) => false,
    }
}

/// 只要知道有没有匹配：碰到第一处就停。
#[derive(Default)]
struct First {
    found: bool,
    binary: bool,
}

impl Sink for First {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, _: &SinkMatch<'_>) -> Result<bool, io::Error> {
        self.found = true;
        Ok(false)
    }

    fn binary_data(&mut self, _: &Searcher, _: u64) -> Result<bool, io::Error> {
        self.binary = true;
        Ok(false)
    }
}

/// 数有几行匹配。
#[derive(Default)]
struct Count {
    lines: u64,
    binary: bool,
}

impl Sink for Count {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> Result<bool, io::Error> {
        self.lines += found.lines().count() as u64;
        Ok(true)
    }

    fn binary_data(&mut self, _: &Searcher, _: u64) -> Result<bool, io::Error> {
        self.binary = true;
        Ok(false)
    }
}
