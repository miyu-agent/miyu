//! 回合在等提前压的那一次（`internal/blueprint/compaction.md` 第十五条第 5 条，施工 6-11 下；施工 CT-5 从 `prepare.rs` 挪出来：
//! 那边到了行数上限）。

use super::Awaiting;
use crate::event::CompactionProgress;
use crate::id::Seq;
use crate::session::Session;
use crate::session::action::Action;
use crate::session::compaction::{Due, expected};
use crate::session::turn::Stage;
use crate::time::Timestamp;

impl Session {
    /// 等在路上的那一次（施工 6-11 下）：回合进 [`Stage::Awaiting`]，推一条进度：`seen` 是它的名字，写了的是已经收到的。
    pub(super) fn await_prepared(
        &mut self,
        at: Timestamp,
        due: Due,
        (seen, written): (Seq, u64),
    ) -> Vec<Action> {
        let expected = expected(due.used);
        let Some(turn) = self.turn.as_mut() else {
            return Vec::new();
        };
        let trigger = due.trigger.clone();
        turn.stage = Stage::Awaiting(Box::new(Awaiting { due, expected }));
        let progress = CompactionProgress {
            seen,
            trigger,
            written,
            expected,
        };
        vec![Action::PushTransient(Session::progress(
            at,
            Some(turn.id),
            turn.cause.clone(),
            progress,
        ))]
    }

    /// 回合在等的那一次来了一段正文（施工 6-11 下，`aside.rs` 的 `aside_delta` 调它）：推一次进度。没在等的什么都不推。
    pub(in crate::session) fn awaited_progress(&mut self, at: Timestamp, upto: Seq) -> Vec<Action> {
        let Some(written) = self.prepare.aside(upto).map(|aside| aside.written()) else {
            return Vec::new();
        };
        let Some(turn) = self.turn.as_ref() else {
            return Vec::new();
        };
        let Stage::Awaiting(awaiting) = &turn.stage else {
            return Vec::new();
        };
        let progress = CompactionProgress {
            seen: upto,
            trigger: awaiting.due.trigger.clone(),
            written,
            expected: awaiting.expected,
        };
        vec![Action::PushTransient(Session::progress(
            at,
            Some(turn.id),
            turn.cause.clone(),
            progress,
        ))]
    }

    /// 回合在等提前压的那一次的，取走等的那一格，回合先放在「收拾」上（接着换上或者当场压）。没在等的没有。
    pub(super) fn take_awaiting(&mut self) -> Option<Box<Awaiting>> {
        let turn = self.turn.as_mut()?;
        if !matches!(turn.stage, Stage::Awaiting(_)) {
            return None;
        }
        match std::mem::replace(&mut turn.stage, Stage::Settling) {
            Stage::Awaiting(awaiting) => Some(awaiting),
            _ => None,
        }
    }
}
