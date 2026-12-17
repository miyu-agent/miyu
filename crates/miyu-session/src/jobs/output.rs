//! 一条后台命令的输出（`internal/blueprint/store.md` 的 `jobs/<编号>.out`）：读的线程一段段交来，照 `spool.rs` 落盘，开头和
//! 末尾留着、中间丢掉，盘上有上限（施工 AUD-8）；报了结束就关上，之后读到的不再写（还拿着管道的孙进程）。结束时把盘上那
//! 一份接成整份、整个挪进 blob（不另抄一份），数出有多少个字。每写进一段、关上时叫一声（施工 V-6 上，会话的任务那一层的
//! 信号）：头带 `wait` 读 `job.output` 的等着它。
//!
//! 人用 `!` 打的命令跑着时的输出（施工 BG-1，`shell.rs`）也是它：照样写、照样关、照样读，只是不存成 blob，跑完了删掉。

use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;

use miyu_kernel::id::ContentHash;
use miyu_kernel::session::Reports;
use miyu_store::blob::Blobs;
use miyu_tool::Text;

use super::spool::{self, Kept, Spool};
use crate::TARGET;

/// 一条后台命令的输出。
pub(super) struct Output {
    /// 开头那一份在哪（`jobs/<编号>.out`、`shell/<序号>.out`）。
    path: PathBuf,
    state: Mutex<State>,
    /// 写进一段、关上时叫一声（施工 V-6 上）。
    changes: Arc<watch::Sender<u64>>,
    /// 一共交来了多少字节，丢掉的中间也算（施工 7-12 下）：过了上限就停掉这条命令。
    written: AtomicU64,
}

/// 拿着锁改的几样：写、关、存成 blob 不交叉，读的照这时的样子开。
struct State {
    /// 写的一头；存成 blob 时拿走。
    spool: Option<Spool>,
    /// 还收：关上了、写不进去了的不收。
    open: bool,
    /// 存好了的：再要的照这一份交，读的读它的 blob。
    stored: Option<(Stored, PathBuf)>,
}

impl Output {
    /// 开头那一份在 `path`、已经建好、开着写的是 `head` 的输出，照 `kept` 留；写进一段、关上时叫 `changes` 一声。
    pub(super) fn new(
        path: PathBuf,
        head: File,
        kept: Kept,
        changes: Arc<watch::Sender<u64>>,
    ) -> Output {
        Output {
            path: path.clone(),
            state: Mutex::new(State {
                spool: Some(Spool::new(path, head, kept)),
                open: true,
                stored: None,
            }),
            changes,
            written: AtomicU64::new(0),
        }
    }

    /// 写一段。关上了的不写；写不进去的（磁盘满了之类）记一行，关上，之后的都不写：命令照跑，读的线程照读，不让它
    /// 卡在写满的管道上。
    pub(super) fn write(&self, text: &str) {
        let mut state = self.lock();
        if !state.open {
            return;
        }
        self.written.fetch_add(text.len() as u64, Ordering::Relaxed);
        if let Some(spool) = state.spool.as_mut()
            && let Err(error) = spool.write(text)
        {
            tracing::warn!(target: TARGET, error = %error, "job output not written");
            state.open = false;
        }
        drop(state);
        bump(&self.changes);
    }

    /// 一共交来了多少字节。
    pub(super) fn written(&self) -> u64 {
        self.written.load(Ordering::Relaxed)
    }

    /// 关上：之后读到的不再写。
    pub(super) fn close(&self) {
        self.lock().open = false;
        bump(&self.changes);
    }

    /// 不要了（人打的命令跑着时的那一份，`shell.rs`）：关上，放掉写的一头，开着的文件跟着关掉，之后删得掉（Windows 上开着
    /// 写的文件删了也还占着名字）。
    pub(super) fn discard(&self) {
        let mut state = self.lock();
        state.open = false;
        state.spool = None;
        drop(state);
        bump(&self.changes);
    }

    /// 这时的输出：存好了的读 blob，没存的照盘上拼（`spool.rs`）。拿着锁开好：正写着的那一头这时不会删段、不会挪走。
    /// 开不了的没有。
    pub(super) fn text(&self, cut: &Reports) -> Option<Box<dyn Text>> {
        let state = self.lock();
        match &state.stored {
            Some((_, path)) => File::open(path)
                .ok()
                .map(|file| Box::new(file) as Box<dyn Text>),
            None => spool::open(&self.path, cut),
        }
    }

    /// 接成整份、挪成 blob，交回它的哈希、有多少个字（Unicode 字符）、最后一段（施工 7-13，[`TAIL`]）。最后一段是二进制的
    /// （施工 SH-5，[`miyu_tool::binary::text`]）不带：回报照「有多少字、用 `jobs output` 读」那一句说，读的那一页里二进制的
    /// 换成一句话，乱码字不进回报。接不成、挪不进的记一行，三样都没有：回报里不写输出，她也就不会去读一份不在的（盘上那一份
    /// 留着，读的照盘上拼）。存过的照存好的那一份交（停掉它的、等它结束的两头都会来要）。碰磁盘，在阻塞线程里调。
    pub(super) fn stored(&self, blobs: &Blobs, cut: &Reports) -> Stored {
        let mut state = self.lock();
        if let Some((stored, _)) = &state.stored {
            return stored.clone();
        }
        state.open = false;
        if let Some(spool) = state.spool.take()
            && let Err(error) = spool.finish(cut)
        {
            tracing::warn!(target: TARGET, error = %error, "job output not joined");
            return Stored::default();
        }
        // 边读边数（盘上最多几十 MiB，施工 AUD-8），不整份读进内存；最后一段只留末尾够用的字节。
        let mut chars = 0;
        let mut end: VecDeque<u8> = VecDeque::new();
        let adopted = blobs.adopt(&self.path, |bytes| {
            chars += spool::count(bytes);
            end.extend(bytes);
            let over = end.len().saturating_sub(TAIL_BYTES);
            end.drain(..over);
        });
        match adopted {
            Ok(hash) => {
                let stored = Stored {
                    tail: (chars > 0)
                        .then(|| tail_of(end.make_contiguous(), TAIL))
                        .filter(|tail| !miyu_tool::binary::text(tail)),
                    chars: Some(chars),
                    output: Some(hash.clone()),
                };
                state.stored = Some((stored.clone(), blobs.path(&hash)));
                stored
            }
            Err(error) => {
                tracing::warn!(target: TARGET, error = %error, "job output not stored");
                Stored::default()
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 叫一声：计数加一，等着的醒来再看一眼。
pub(super) fn bump(changes: &watch::Sender<u64>) {
    changes.send_modify(|count| *count = count.wrapping_add(1));
}

/// 回报里带的最后一段最多几个字（施工 7-13，2026-10-20 项目主人提的：输出不长就直接带上）。
pub(crate) const TAIL: usize = 2000;

/// 留末尾多少字节就够 [`TAIL`] 个字：一个字最多 4 个字节，再多留一点好切在行首。
const TAIL_BYTES: usize = TAIL * 4 + 4;

/// 存好的输出：blob、字数、最后一段。
#[derive(Debug, Default, Clone)]
pub(super) struct Stored {
    pub(super) output: Option<ContentHash>,
    pub(super) chars: Option<u64>,
    pub(super) tail: Option<String>,
}

/// 末尾的 `end` 字节里最后 `most` 个字：开头切在一个字中间的照 `\u{FFFD}` 解，再去掉；不是从一行开头起的，从下一行起
/// （下一行在后一半里才这样切，不然照字切）。
pub(crate) fn tail_of(end: &[u8], most: usize) -> String {
    let text = String::from_utf8_lossy(end);
    let total = text.chars().count();
    if total <= most {
        return text.into_owned();
    }
    let start = text
        .char_indices()
        .nth(total - most)
        .map_or(text.len(), |(at, _)| at);
    let part = &text[start..];
    if text[..start].ends_with('\n') {
        return part.to_string();
    }
    match part.find('\n') {
        Some(at) if at < part.len() / 2 => part[at + 1..].to_string(),
        _ => part.to_string(),
    }
}
