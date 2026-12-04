//! 排队的消息（`internal/designs/02-内核.md` 第六节「排队的消息」）：回合进行中来的消息排着队，
//! 下一次请求里就有它；最后一步里排着的，回合结束时接着开一轮；打断退回时撤回来。回合中途到的回报照同一条走（施工
//! 7-2，`jobs.rs`）：只是打断时不撤回、也不由它接着开，没人看着的一次性会话不由它接着开。不打断也退得回一条（施工 Q-W，
//! `session.withdraw`，`withdraw.rs`；带上了还没回字的施工 WD-10）。

use super::Session;
use super::jobs::Waker;
use crate::event::{Body, EndReason, Event, MessageWithdrawn};
use crate::id::{CommandId, Seq};
use crate::origin::By;
use crate::time::Timestamp;

impl Session {
    /// 回合进行中来了一条消息：排进队里，等下一次请求。这一轮从这一刻起照说它的人降（施工 SEC-9，`trust.rs`）。
    pub(super) fn enqueue(&mut self, message: Seq, cause: CommandId) {
        let spoken = self.spoken(message);
        if let Some(turn) = self.turn.as_mut() {
            turn.queued.push((message, Some(cause)));
        }
        self.lower_trust(spoken);
    }

    /// 结束正在进行的回合。还有排着队的消息、没听到的回报，接着开下一轮，由最后那一条触发，`cause` 是它的；两轮在
    /// 同一批里追加。回报不由打断接着开：人刚叫停，留到下一轮；没人看着的一次性会话也不开（施工 7-2），人建的定时任务除外
    /// （施工 SC-1）。返回追加的事件。
    pub(super) fn finish_turn(
        &mut self,
        at: Timestamp,
        by: By,
        cause: Option<CommandId>,
        reason: EndReason,
    ) -> Vec<Event> {
        let reports = reason != EndReason::Interrupted;
        // 这一轮没有下一步了，挂着的监视命令的行这时记下，照回报接着开（施工 MN-1 上，`watch.rs`）。
        let lines = self.record_pending_lines(at);
        let next = self.turn.as_ref().and_then(|turn| {
            let message = turn
                .queued
                .last()
                .map(|(seq, cause)| (*seq, cause.clone(), None));
            // 回报叫醒的这一串用完了的，回报不接着开（审计 R3E-2，`chain.rs`）。由 respond 并进来的几条开的（施工 RT-1）
            // 带上这一轮那一句：接着开的这一轮就是为了答它们。
            let report = turn
                .reports
                .iter()
                .rev()
                .find(|arrived| self.attended(&arrived.waker) && !self.held_back(&arrived.waker))
                .filter(|_| reports)
                .map(|arrived| {
                    let tail = matches!(arrived.waker, Waker::Joined)
                        .then(|| turn.tail.clone())
                        .flatten();
                    (arrived.seq, arrived.cause.clone(), tail)
                });
            message
                .into_iter()
                .chain(report)
                .max_by_key(|(seq, _, _)| *seq)
        });
        // 接着开的一轮照带过去的几句算是谁叫的（施工 SEC-9）：不照触发的那一条，它可能是她自己派出去的回报。
        let carried = self.turn.as_ref().map(|turn| self.carried(turn));
        let mut events = lines;
        events.push(self.end_turn(at, by, cause.clone(), reason));
        match next {
            Some((trigger, cause, tail)) => {
                events.extend(self.open_turn_on(at, trigger, Vec::new(), cause, tail));
                if let (Some(turn), Some(carried)) = (self.turn.as_mut(), carried) {
                    turn.trust = carried;
                }
            }
            None => events.extend(self.seal_if_done(at, cause)),
        }
        events
    }

    /// 打断退回：把排着队的撤回来，追加一条 `message.withdrawn`，`by` 是打断的人、`cause` 是
    /// 打断的命令。没有排着队的，什么都不追加。撤回以后队里是空的，回合结束时不再接着开。
    pub(super) fn withdraw_queued(
        &mut self,
        at: Timestamp,
        by: &By,
        cause: &CommandId,
    ) -> Option<Event> {
        let turn = self.turn.as_mut()?;
        let messages: Vec<Seq> = turn.queued.drain(..).map(|(seq, _)| seq).collect();
        if messages.is_empty() {
            return None;
        }
        let body = Body::MessageWithdrawn(MessageWithdrawn { messages });
        Some(self.record(at, by.clone(), Some(cause.clone()), body))
    }
}
