//! 账本里撤销、恢复的几条（`internal/blueprint/kernel/history.md`「账本查的规矩」「账本记下的变化」）：撤的是哪几轮，
//! 能不能恢复；撤掉的压缩跟着这一次撤销记着，恢复时一起回来（施工 6-9）。第一轮只撤一截的（施工 UN-2），那一轮还在，
//! 撤掉的那一截从第几条起另记着。

use super::Ledger;
use crate::event::{Span, TurnUnreverted};
use crate::id::{Seq, TurnId};

/// 还能恢复的一次撤销：撤了哪几轮（第一轮从第几条起、跟着撤的几句人话），跟着撤掉了哪几次压缩。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Undone {
    pub(super) turns: Vec<TurnId>,
    from: Option<Seq>,
    messages: Vec<Seq>,
    compactions: Vec<Compaction>,
}

/// 一次还算数的压缩：在哪一轮、它自己是第几条、替代到哪。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Compaction {
    pub(super) turn: TurnId,
    pub(super) seq: Seq,
    pub(super) upto: Seq,
}

impl Ledger {
    /// 撤销：没有回合在进行；撤的是还在有效历史里的某一轮，和它以后还在的每一轮，照先后，一轮
    /// 不漏（`02-内核.md` 第六节「撤销与恢复」）。中间的一轮不能单独撤：后面几轮都是看着它做的。第一轮只撤一截的
    /// （施工 UN-2），`from` 落在那一轮里、还没撤掉的那一段上，跟着撤的几句人话在它前面、也在那一轮里。
    pub(super) fn check_revert(&self, span: Span<'_>) -> Result<(), String> {
        if let Some(open) = self.open {
            return Err(format!(
                "turn {open} is still running; nothing can be undone"
            ));
        }
        let Some(&first) = span.turns.first() else {
            return Err("the list of undone turns is empty".to_string());
        };
        if let Some(turn) = span
            .turns
            .iter()
            .find(|turn| self.turns.binary_search(turn).is_err())
        {
            return Err(format!(
                "turn {turn} is not in the current history: no such turn, or already undone"
            ));
        }
        let expected = self.turns_from(first).unwrap_or_default();
        if span.turns != expected.as_slice() {
            return Err(format!(
                "undo every turn from {first} on, in order: {}",
                listed(&expected)
            ));
        }
        self.check_cut(first, span)
    }

    /// 只撤一截的（施工 UN-2）：`from` 在第一轮开头以后、那一轮还没撤掉的那一段里；跟着撤的几句在开头和 `from` 之间。
    fn check_cut(&self, first: TurnId, span: Span<'_>) -> Result<(), String> {
        let Some(from) = span.from else {
            return match span.messages.is_empty() {
                true => Ok(()),
                false => Err("messages come only with from".to_string()),
            };
        };
        let end = self.end_of(first);
        if from <= first.started() || from >= end {
            return Err(format!("the cut {from} is not inside turn {first}"));
        }
        match span
            .messages
            .iter()
            .find(|message| **message <= first.started() || **message >= from)
        {
            Some(message) => Err(format!(
                "message {message} is not in turn {first} before the cut {from}"
            )),
            None => Ok(()),
        }
    }

    /// 还没撤掉的回合 `turn` 到哪一条为止（不含）：撤过一截的到那一截，后面还有一轮的到它的开头，不然到下一条。
    fn end_of(&self, turn: TurnId) -> Seq {
        let next = self
            .turns
            .iter()
            .find(|later| **later > turn)
            .map_or(self.next, |later| later.started());
        self.cut
            .iter()
            .filter(|(cut, _)| *cut == turn)
            .map(|(_, from)| *from)
            .fold(next, Seq::min)
    }

    /// 恢复：正好是最近一次撤销的那几轮（只撤一截的，那一截也一样）；那以后没开过回合，也没压缩过。
    pub(super) fn check_unrevert(&self, span: Span<'_>) -> Result<(), String> {
        match self.undone.last() {
            None => Err(
                "nothing to redo: no undo yet, or a turn or a compaction came after it".to_string(),
            ),
            Some(last)
                if last.turns != span.turns
                    || last.from != span.from
                    || last.messages != span.messages =>
            {
                Err(format!(
                    "redo the turns of the latest undo: {}",
                    listed(&last.turns)
                ))
            }
            Some(_) => Ok(()),
        }
    }

    /// 查过了：撤的正好是从第一轮起还没撤掉的后面一截；这几轮里的压缩跟着撤掉，记在这一次撤销上。第一轮只撤一截的，
    /// 那一轮留着，只撤它序号不小于 `from` 的压缩，那一截另记着（施工 UN-2）。
    pub(super) fn record_revert(&mut self, span: Span<'_>) {
        let Some(&first) = span.turns.first() else {
            return;
        };
        let turns = match span.from {
            Some(_) => self.turns.partition_point(|turn| *turn <= first),
            None => self.turns.partition_point(|turn| *turn < first),
        };
        self.turns.truncate(turns);
        let kept = self.compactions.partition_point(|compaction| {
            compaction.turn < first
                || span
                    .from
                    .is_some_and(|from| compaction.turn == first && compaction.seq < from)
        });
        if let Some(from) = span.from {
            self.cut.push((first, from));
        }
        self.undone.push(Undone {
            turns: span.turns.to_vec(),
            from: span.from,
            messages: span.messages.to_vec(),
            compactions: self.compactions.split_off(kept),
        });
    }

    /// 最近一次撤销去掉，那几轮和跟着撤掉的压缩回来；只撤了一截的，那一截回来。
    pub(super) fn record_unrevert(&mut self) {
        if let Some(undone) = self.undone.pop() {
            let skip = match undone.from {
                Some(_) => {
                    self.cut.pop();
                    1
                }
                None => 0,
            };
            self.turns.extend(undone.turns.into_iter().skip(skip));
            self.compactions.extend(undone.compactions);
        }
    }

    /// 最近一次还能恢复的撤销，恢复它的那一条照原样写的样子（施工 UN-2）；没有能恢复的就没有。
    pub fn last_undo(&self) -> Option<TurnUnreverted> {
        self.undone.last().map(|undone| TurnUnreverted {
            turns: undone.turns.clone(),
            from: undone.from,
            messages: undone.messages.clone(),
        })
    }

    /// 回合 `turn` 里第 `seq` 条还在：那一轮没撤掉，也不在撤掉的那一截里（施工 UN-2）。
    pub(super) fn kept(&self, turn: TurnId, seq: Seq) -> bool {
        self.turns.binary_search(&turn).is_ok()
            && !self
                .cut
                .iter()
                .any(|(cut, from)| *cut == turn && seq >= *from)
    }
}

/// 几个回合编号，写成「11, 12」。
fn listed(turns: &[TurnId]) -> String {
    let turns: Vec<String> = turns.iter().map(ToString::to_string).collect();
    turns.join(", ")
}
