//! 另记的几张表（派出去过的任务、待办、包的状态）里一项是哪一条记下的、被几次撤销盖着（施工 UN-2）。
//!
//! 只撤一截的撤销和后来撤整轮的撤销会盖到同一项：恢复整轮时那一截照旧撤着。所以记被几次撤销盖着，不记撤没撤：撤销照
//! [`Span::covers`] 加一，恢复同一个范围减一；恢复只恢复最近那一次，加减正好对上。

use crate::event::{Event, Span};
use crate::id::{Seq, TurnId};

/// 一项是哪一条记下的、被几次撤销盖着。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Mark {
    turn: Option<TurnId>,
    seq: Seq,
    undos: u32,
}

impl Mark {
    /// 第 `event` 条记下的一项，还没撤。
    pub(super) fn of(event: &Event) -> Mark {
        Mark {
            turn: event.turn,
            seq: event.seq,
            undos: 0,
        }
    }

    /// 撤销（`undo` 是真）、恢复（假）管到它的，照数。管不到的不动。
    pub(super) fn note(&mut self, span: Span<'_>, undo: bool) {
        if span.covers(self.turn, self.seq) {
            self.undos = match undo {
                true => self.undos.saturating_add(1),
                false => self.undos.saturating_sub(1),
            };
        }
    }

    /// 撤掉了：还能恢复的、恢复不了的都算。
    pub(super) fn undone(&self) -> bool {
        self.undos > 0
    }

    /// 记下它的那一条的序号（施工 KF-1：常驻的事实照它排）。
    pub(super) fn seq(&self) -> Seq {
        self.seq
    }

    /// 在这次撤销管到的范围里。
    pub(super) fn within(&self, span: Span<'_>) -> bool {
        span.covers(self.turn, self.seq)
    }
}
