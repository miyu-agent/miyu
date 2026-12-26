//! 在路上的摘要请求多记的一格（施工 6-2 上；施工 CT-5 从 `compaction.rs` 挪出来：那边到了行数上限）。

use super::{Due, Written};
use crate::accumulate::Delta;
use crate::event::{CompactTrigger, CompactionProgress};
use crate::id::Seq;
use crate::session::input::Reread;

/// 在路上的摘要请求多记的。
#[derive(Debug)]
pub(in crate::session) struct Compacting {
    /// 替代到哪一条，也是这次请求的 `seen`。
    pub(super) upto: Seq,
    /// 哪一种压缩：记进这次请求的 `model.called`，失败照它数（施工 6-6 上）；手动的不数（施工 6-8）。
    pub(super) trigger: CompactTrigger,
    /// 手动压缩时人附的要求：接进摘要指令，原样记进 `context.compacted`（施工 6-8）。
    pub(super) instructions: Option<String>,
    /// 压完很快又到线连着的第几次，写进 `context.compacted`（施工 6-6 上）。
    pub(super) refills: Option<u32>,
    /// 压之前的用量：过了线的那一次主请求算出的（施工 6-3 下，推 `compaction.done`）。
    pub(super) before: u64,
    /// 估计要写多少字。
    pub(super) expected: u64,
    /// 到这时收到的正文字数，只数正文块的。
    pub(super) written: Written,
    /// 交给执行器重读的候选，真实的位置（施工 6-5）；没交的是空的。
    pub(super) paths: Vec<String>,
    /// 执行器送回的重读结果，和 `paths` 一个对一个；没收到的没有。
    pub(super) reread: Option<Vec<Reread>>,
    /// 截短重试截到第几条（施工 6-6 中，`shorten.rs`）；没截过的没有。
    pub(super) cut: Option<Seq>,
    /// 一共截掉了几组（施工 UP-2）：写进 `context.compacted` 的 `truncated`。
    pub(super) groups: u32,
    /// 截着再试了几次。
    pub(super) tries: u32,
    /// 是隔离式（施工 6-6 下）：不带工具面，system 换成那一句。
    pub(super) isolated: bool,
}

impl Compacting {
    /// 刚发出去、还没写字的进度（施工 6-3 下）。
    pub(in crate::session) fn started(&self) -> CompactionProgress {
        CompactionProgress {
            seen: self.upto,
            trigger: self.trigger.clone(),
            written: 0,
            expected: self.expected,
        }
    }

    /// 压之前的用量。
    pub(in crate::session) fn before(&self) -> u64 {
        self.before
    }

    /// 哪一种压缩。
    pub(in crate::session) fn trigger(&self) -> &CompactTrigger {
        &self.trigger
    }

    /// 截到第几条、截着再试了几次（施工 6-6 中）。
    pub(in crate::session) fn shortened(&self) -> (Option<Seq>, u32) {
        (self.cut, self.tries)
    }

    /// 一共截掉了几组（施工 UP-2）。
    pub(in crate::session) fn groups(&self) -> u32 {
        self.groups
    }

    /// 是隔离式（施工 6-6 下）。
    pub(in crate::session) fn isolated(&self) -> bool {
        self.isolated
    }

    /// 这次压缩压什么（施工 6-7）：被动压缩再来、截短、改走隔离式时照它再压一次，不看压缩线。
    pub(in crate::session) fn due(&self) -> Due {
        Due {
            upto: self.upto,
            used: self.before,
            refills: self.refills,
            trigger: self.trigger.clone(),
            instructions: self.instructions.clone(),
        }
    }

    /// 压完很快又到线连着的第几次。
    pub(in crate::session) fn refills(&self) -> Option<u32> {
        self.refills
    }

    /// 人附的要求（施工 6-8）。
    pub(in crate::session) fn instructions(&self) -> Option<String> {
        self.instructions.clone()
    }

    /// 执行器送回了重读结果（施工 6-5）：一个对一个的才收。
    pub(in crate::session) fn reread(&mut self, files: Vec<Reread>) {
        if files.len() == self.paths.len() {
            self.reread = Some(files);
        }
    }

    /// 交给执行器的候选，和送回来的重读结果（施工 6-5）。
    pub(in crate::session) fn rebuild_inputs(&self) -> (Vec<String>, Option<Vec<Reread>>) {
        (self.paths.clone(), self.reread.clone())
    }

    /// 收到一段增量：正文块的字记上。是正文的一段字，交回要推给头的进度。
    pub(in crate::session) fn take(&mut self, delta: &Delta) -> Option<CompactionProgress> {
        self.written.take(delta).then(|| CompactionProgress {
            seen: self.upto,
            trigger: self.trigger.clone(),
            written: self.written.chars(),
            expected: self.expected,
        })
    }
}
