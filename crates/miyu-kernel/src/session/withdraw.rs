//! 不打断，退回一句（施工 Q-W，`session.withdraw`；蓝图 `kernel/session.md`「排队的消息」第 6 条）：排着的退回来，回合照跑。
//! 被在路上的请求带上了、那一次一个字都还没回的也退得回（施工 WD-10，项目主人 2026-12-04 定，口径同 LiteMiyu 的 WD-1）：
//! 退回它，照撤掉重发（施工 4-15，`supersede.rs`）撤掉那一次，落了盘照没有它的有效历史重发，和从没说过它时发的一样。
//!
//! 「一个字都还没回」照撤掉重发的同一个判法（[`super::call::Call::silent`]）：这一次的增量一段都没到，正文、思考、工具调用、
//! 供应商侧工具都算增量。内核一条一条处理输入：增量先到的，这一次不再算没回字，退回拒 `already_heard`；退回先到的，那一次
//! 撤掉了，之后到的增量照撤掉的请求不理（`seen` 对不上）。
//!
//! 带上了的退不回的几种，一律拒 `already_heard`：带上它的请求回了字、出错或者被撤掉以后下一次还没发出去（这时没有在等的
//! 请求）、在发摘要请求（摘要里可能有它）；有回复、说完了的请求、压缩听到过它（账本查，`ledger/queue.rs`）；这一轮里有事
//! 是因为它才有的（急着插话跳过的调用、作废的确认和提问、人用 `!` 跑过的命令）：退回它，那些事留下却没了来由。开这一轮的
//! 那一句不在里面（它不是回合中途排进来的）。

use super::action::{Action, Reason};
use super::turn::{Stage, Turn};
use super::{Session, rejected};
use crate::event::{Body, MessageWithdrawn};
use crate::id::{CommandId, Seq, TurnId};
use crate::origin::By;
use crate::time::Timestamp;

impl Session {
    /// 不打断，退回一句：`message` 不写的退回最新的一条，追加一条只有它的 `message.withdrawn`，回合照跑。排着的、在路上的
    /// 请求带上了而它一个字都还没回的（施工 WD-10）才退得回；带上了的，退回以后撤掉那一次请求，落了盘重发。写了、退不回的拒绝
    /// `already_heard`；没写、没有退得回的拒绝 `nothing_queued`。回应只附那条 `message.withdrawn`。
    pub(super) fn withdraw(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        message: Option<Seq>,
    ) -> Vec<Action> {
        let (seq, carried) = match self.withdrawable(message) {
            Ok(found) => found,
            Err(reason) => return vec![rejected(id, reason)],
        };
        if let Some(turn) = self.turn.as_mut() {
            turn.queued.retain(|(queued, _)| *queued != seq);
            turn.heard.retain(|(heard, _)| *heard != seq);
        }
        let body = Body::MessageWithdrawn(MessageWithdrawn {
            messages: vec![seq],
        });
        let event = self.record(at, by, Some(id.clone()), body);
        self.accept(id.clone(), vec![event.seq]);
        let mut events = vec![event];
        let mut stop = None;
        // 撤掉在路上的那一次，记在退回后面：撤掉它的是这个命令（施工 4-15 的那一条 `model.called`，结果是 `superseded`）。
        if carried && let Some((superseded, cancel)) = self.supersede(at, &id) {
            events.extend(superseded);
            stop = Some(cancel);
        }
        let mut actions = vec![Action::Append(events)];
        actions.extend(stop);
        actions
    }

    /// 这次退回退哪一条、是不是已经被带上了的；退不回的交回原因。排着的都比带上了的新：不写的先退排着的最新一条。
    fn withdrawable(&self, message: Option<Seq>) -> Result<(Seq, bool), Reason> {
        // 排着的也照账本再查一遍：摘要请求说完了就算她听到了（账本照它出队），这时还在队里的退了，账本不收。
        let (queued, carried) = match self.turn.as_ref() {
            Some(turn) => (
                turn.queued
                    .iter()
                    .map(|(seq, _)| *seq)
                    .filter(|seq| self.ledger.withdrawable(*seq))
                    .collect(),
                self.carried_unanswered(turn),
            ),
            None => (Vec::new(), Vec::new()),
        };
        match message {
            Some(message) if queued.contains(&message) => Ok((message, false)),
            Some(message) if carried.contains(&message) => Ok((message, true)),
            Some(_) => Err(Reason::AlreadyHeard),
            None => queued
                .last()
                .map(|seq| (*seq, false))
                .or_else(|| carried.last().map(|seq| (*seq, true)))
                .ok_or(Reason::NothingQueued),
        }
    }

    /// 带上了、还退得回的几句，照先后（施工 WD-10）：在路上的是主请求、一个字都还没回，它们没被回复和说完了的请求听到过，
    /// 这一轮也没有因为它们才有的事。
    fn carried_unanswered(&self, turn: &Turn) -> Vec<Seq> {
        let Stage::Asking(call) = &turn.stage else {
            return Vec::new();
        };
        if call.compaction.is_some() || !call.silent() {
            return Vec::new();
        }
        turn.heard
            .iter()
            .filter(|(seq, cause)| {
                self.ledger.withdrawable(*seq)
                    && !cause
                        .as_ref()
                        .is_some_and(|cause| self.acted_on(turn.id, cause))
            })
            .map(|(seq, _)| *seq)
            .collect()
    }

    /// 回合 `turn` 里有别的事是因为命令 `cause` 才有的：说的那一句、撤掉重发的那一次请求以外，`cause` 是它的事件。
    fn acted_on(&self, turn: TurnId, cause: &CommandId) -> bool {
        self.history
            .events()
            .iter()
            .rev()
            .take_while(|event| event.seq >= turn.started())
            .any(|event| {
                event.cause.as_ref() == Some(cause)
                    && !matches!(event.body, Body::MessageUser(_) | Body::ModelCalled(_))
            })
    }
}
