//! 收匹配的行和前后带出来的行（施工 AUD-9，审计 M-15）。原来只有匹配的行算进「收够就停」，带出来的行不算：`context` 写
//! 10000，一处匹配就收两万行，核心多占几百 MB，给她看的只有开头 64 KiB。现在收下来的每一行都算：
//!
//! - `offset` 前面跳过的匹配只数个数，不留字；
//! - 还没碰到下一处匹配的前文只留离它最近的 `before` 行，字数不过剩下地方的一半：另一半留给匹配的行和后文；
//! - 收下的字（加上换行）一共到了 [`Quota::room`]，再来一行就停，记下截了（[`Collect::cut`]），写的时候说后面还有。
//!
//! 前后各带几行由这里自己数（照 ripgrep 的规矩：前文、后文重了的只算一次）：库自己带前后行时，交来的带出来的行都在前文、
//! 后文里，照收；前文装不下库的缓冲、改成 passthru 一行一行交的时候（`search.rs` 的 `line_by_line_searcher`），收下来的一样。

use std::collections::VecDeque;
use std::io;

use grep_searcher::{Searcher, Sink, SinkContext, SinkMatch};

use super::LINE_CHARS;
use super::search::Line;

/// 一次搜还能收多少：几个文件接着用同一份。
#[derive(Debug, Clone, Copy)]
pub(super) struct Quota {
    /// 还要跳过几处匹配（`offset`）。
    pub(super) skip: usize,
    /// 还要收几处匹配：这一页的几处，多一处才知道后面还有。
    pub(super) matches: usize,
    /// 还能收多少字节的字：一行算它的字节数加一（换行）。
    pub(super) room: usize,
}

/// 一个文件里收下的。
pub(super) struct Collect {
    quota: Quota,
    before: usize,
    after: usize,
    /// 跳过的匹配有几处。
    pub(super) skipped: usize,
    /// 收下的匹配有几处。
    pub(super) matches: usize,
    /// 收下的行，照行号先后。
    pub(super) lines: Vec<Line>,
    /// 还没碰到下一处匹配的前文，最多 `before` 行、剩下地方的一半。
    window: VecDeque<Line>,
    /// `window` 里的字一共多少字节（同 [`Quota::room`] 的算法）。
    window_bytes: usize,
    /// 上一处匹配后面还要带几行。
    after_left: usize,
    /// 这个文件里收过要给她看的匹配：之后后文照收。
    started: bool,
    /// 到了 [`Quota::room`] 停下的。
    pub(super) cut: bool,
    /// 是二进制文件。
    pub(super) binary: bool,
}

impl Collect {
    /// 照 `quota` 收，匹配的行前面带 `before` 行、后面带 `after` 行。
    pub(super) fn new(quota: Quota, before: usize, after: usize) -> Collect {
        Collect {
            quota,
            before,
            after,
            skipped: 0,
            matches: 0,
            lines: Vec::new(),
            window: VecDeque::new(),
            window_bytes: 0,
            after_left: 0,
            started: false,
            cut: false,
            binary: false,
        }
    }

    /// 收完这个文件还剩的。
    pub(super) fn left(&self) -> Quota {
        self.quota
    }

    /// 收下一行：没地方了的不收，记下截了。
    fn keep(&mut self, line: Line) -> bool {
        let cost = cost(&line);
        if self.quota.room < cost {
            self.cut = true;
            return false;
        }
        self.quota.room = self.quota.room.saturating_sub(cost);
        self.lines.push(line);
        true
    }

    /// 一处要给她看的匹配：先收下它前面攒着的前文。前文放不下的先扔离它远的，匹配的这一行总要留得下：头一处匹配来的时候
    /// 地方是满的，一行最多两千来个字节，留得下。
    fn wanted(&mut self, line: Line) -> bool {
        let need = cost(&line);
        while self.window_bytes + need > self.quota.room {
            match self.window.pop_front() {
                Some(dropped) => self.window_bytes -= cost(&dropped),
                None => break,
            }
        }
        self.window_bytes = 0;
        while let Some(before) = self.window.pop_front() {
            if !self.keep(before) {
                return false;
            }
        }
        if !self.keep(line) {
            return false;
        }
        self.started = true;
        self.after_left = self.after;
        self.quota.matches -= 1;
        self.matches += 1;
        true
    }

    /// 一行不是匹配的：在后文里的收下，别的攒成下一处匹配的前文。
    fn other(&mut self, line: Line) -> bool {
        if self.after_left > 0 {
            self.after_left -= 1;
            if self.started {
                return self.keep(line);
            }
        }
        if self.before == 0 {
            return true;
        }
        self.window_bytes += cost(&line);
        self.window.push_back(line);
        while self.window.len() > self.before || self.window_bytes > self.quota.room / 2 {
            match self.window.pop_front() {
                Some(dropped) => self.window_bytes -= cost(&dropped),
                None => break,
            }
        }
        true
    }
}

impl Sink for Collect {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> Result<bool, io::Error> {
        let first = found.line_number().unwrap_or(0);
        for (at, bytes) in (first..).zip(found.lines()) {
            if self.quota.matches == 0 {
                return Ok(false);
            }
            if self.quota.skip > 0 {
                // 跳过的只数，不留字；它后面的行可能是下一处匹配的前文，照 `other` 攒。
                self.quota.skip -= 1;
                self.skipped += 1;
                self.after_left = self.after;
                continue;
            }
            if !self.wanted(line(at, bytes, true)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn context(&mut self, _: &Searcher, context: &SinkContext<'_>) -> Result<bool, io::Error> {
        let number = context.line_number().unwrap_or(0);
        Ok(self.other(line(number, context.bytes(), false)))
    }

    fn binary_data(&mut self, _: &Searcher, _: u64) -> Result<bool, io::Error> {
        self.binary = true;
        Ok(false)
    }
}

/// 一行占多少：字的字节数加一个换行。
fn cost(line: &Line) -> usize {
    line.text.len() + 1
}

/// 一行的字：去掉行尾的换行和回车，不是 UTF-8 的字节换成替换符，截到 [`LINE_CHARS`] 个字。
pub(super) fn line(number: u64, bytes: &[u8], matched: bool) -> Line {
    let bytes = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    // 一个字最多 4 个字节：只解够截的那几个字的，几百 KB 的一行不整行拷一遍。
    let head = &bytes[..bytes.len().min((LINE_CHARS + 1) * 4)];
    let text = String::from_utf8_lossy(head);
    let text = match text.char_indices().nth(LINE_CHARS) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.into_owned(),
    };
    Line {
        number,
        text,
        matched,
    }
}

#[cfg(test)]
mod tests;
