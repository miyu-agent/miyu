//! 看守查撤掉重发（施工 4-15，`session/supersede.rs`）：撤掉的只有一个字都还没回的主请求，用量、金额都没有，前面紧挨着的
//! 是撤掉它的那条回合里来的消息，或者退回带上了的那一句的 `message.withdrawn`（施工 WD-10）；后面那一次主请求是重发，不算步数。
//! 退回时哪几句带上了还退得回也在这里算（[`Watch::carried_now`]）。

use super::*;
use crate::event::{CallResult, ModelCalled};

impl Watch {
    /// 一条结果是撤掉重发的 `model.called`；`before` 是这一批里它前面那一条。
    pub(super) fn superseded_called(&mut self, called: &ModelCalled, before: Option<&Event>) {
        let seed = self.seed;
        self.seen_paths.insert("撤掉重发");
        assert!(
            !self.retries.spoke.contains(&called.seen),
            "种子 {seed}：回过字的请求 {} 也撤掉了",
            called.seen
        );
        assert_eq!(called.usage, None, "种子 {seed}：撤掉重发的请求不该有用量");
        assert!(
            before.is_some_and(|event| matches!(
                event.body,
                Body::MessageUser(_) | Body::MessageWithdrawn(_)
            ) && event.turn.is_some()
                && event.seq > called.seen),
            "种子 {seed}：撤掉重发的紧跟在回合里来的那条消息、退回的那一条后面：{before:?}"
        );
        self.retries.superseded = true;
    }

    /// 在路上的那次发出去了、一个字都还没回：随机输入这时多半先来增量（`random.rs`），不然常常撤掉重发，走不到调工具的
    /// 那些路。
    pub(in super::super) fn silent(&self) -> bool {
        self.asking
            .is_some_and(|seen| self.sent.contains(&seen) && !self.retries.spoke.contains(&seen))
    }

    /// 发主请求：撤掉重发以后的那一次是重发，不算步数。交回是不是。
    pub(super) fn superseded_resend(&mut self) -> bool {
        std::mem::take(&mut self.retries.superseded)
    }

    /// 带上了、这时还退得回的几句，照先后（施工 WD-10）：在路上的主请求 `in_flight` 一个字都还没回，它带上的（看到过没回答的、
    /// 排队里不晚于它的）里面，这一轮的回复、说完了或者被打断的主请求、压缩都没听到过，这一轮也没有因为它才有的事（撤掉重发的
    /// 请求和那句话本身以外，`cause` 是那句话的命令的事件）。
    pub(super) fn carried_now(&self, in_flight: Option<Seq>) -> Vec<Seq> {
        let Some(seen) = in_flight.filter(|seen| !self.retries.spoke.contains(seen)) else {
            return Vec::new();
        };
        let start = self.open_turn().started();
        let turn: Vec<&Event> = self.events.iter().filter(|e| e.seq >= start).collect();
        let heard = |seq: Seq| {
            turn.iter().any(|event| match &event.body {
                Body::MessageAssistant(reply) => reply.seen >= seq,
                Body::ContextCompacted(compacted) => compacted.upto >= seq,
                Body::ModelCalled(called) => {
                    !called.aside()
                        && called.seen >= seq
                        && matches!(called.result, CallResult::Ok | CallResult::Interrupted)
                }
                _ => false,
            })
        };
        let acted = |seq: Seq| {
            let cause = turn
                .iter()
                .find(|event| event.seq == seq)
                .and_then(|event| event.cause.clone());
            cause.is_some_and(|cause| {
                turn.iter().any(|event| {
                    event.cause.as_ref() == Some(&cause)
                        && !matches!(event.body, Body::MessageUser(_) | Body::ModelCalled(_))
                })
            })
        };
        let queue = &self.queue;
        let mut carried: Vec<Seq> = queue
            .heard
            .iter()
            .chain(queue.queued.iter().filter(|queued| **queued <= seen))
            .copied()
            .filter(|seq| !heard(*seq) && !acted(*seq))
            .collect();
        carried.sort();
        carried
    }
}
