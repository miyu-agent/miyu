//! 正在进行的回合里还退得回的话（`internal/designs/02-内核.md` 第六节「排队的消息」，施工 Q-W、WD-10）：回合中途来的
//! `message.user` 先排着；被请求带上了、还没有回复听到它的，也还退得回（施工 WD-10：带上它的请求一个字都还没回就被撤掉、出错
//! 了）。回复（`message.assistant`）、说完了或者被打断的请求、压缩听到了它，就退不回了：发出去过的请求前缀断了也不要紧，
//! 要紧的是她回应过的话不能从历史里抽走。排着的那一份和以前一模一样，只多了带上了的那一份：以前收的日志现在照收。

use std::collections::BTreeSet;

use crate::event::{Body, CallResult, Event};
use crate::id::Seq;

/// 正在进行的回合里还退得回的话：排着的（还没被哪次请求带上），带上了、还没回复听到的。回合开始、结束时清空。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Queue {
    /// 排着的：回合中途来的 `message.user`，还没被哪次请求看到过。载入时照它接着干（`session/load.rs`）。
    pub(super) queued: BTreeSet<Seq>,
    /// 带上了还没回复听到的（施工 WD-10）：看到它的请求都是出错、撤掉重发的，压缩也没替代到它。
    carried: BTreeSet<Seq>,
}

impl Queue {
    /// 第 `message` 条还退得回。
    pub(super) fn withdrawable(&self, message: Seq) -> bool {
        self.queued.contains(&message) || self.carried.contains(&message)
    }

    /// 撤回的都还退得回，一条不重复。
    pub(super) fn check(&self, messages: &[Seq]) -> Result<(), String> {
        if messages.is_empty() {
            return Err("the list of withdrawn messages is empty".to_string());
        }
        let mut seen = BTreeSet::new();
        for message in messages {
            if !self.withdrawable(*message) || !seen.insert(*message) {
                return Err(format!(
                    "event {message} is not a withdrawable message of the running turn: not a message, already heard by a reply or a finished request, not in this turn, or already withdrawn"
                ));
            }
        }
        Ok(())
    }

    /// 记下查过的一条。账本已经查过带回合编号的事件属于正在进行的回合。
    pub(super) fn record(&mut self, event: &Event) {
        match &event.body {
            Body::TurnStarted(_) | Body::TurnEnded(_) => {
                self.queued.clear();
                self.carried.clear();
            }
            Body::MessageUser(_) if event.turn.is_some() => {
                self.queued.insert(event.seq);
            }
            Body::MessageWithdrawn(withdrawn) => {
                for message in &withdrawn.messages {
                    self.queued.remove(message);
                    self.carried.remove(message);
                }
            }
            // 回顾这类辅助请求不算她听到了排着的话（施工 3-8 四补）：它不是主对话的请求。出错、撤掉重发的请求带上了，可她
            // 一个字都没回应过（出错前回了半截的，半截回复先落了盘，已经拿掉了），还退得回（施工 WD-10）。
            Body::ModelCalled(called) if !called.aside() => {
                let later = self.queued.split_off(&called.seen.next());
                let taken = std::mem::replace(&mut self.queued, later);
                if matches!(called.result, CallResult::Error | CallResult::Superseded) {
                    self.carried.extend(taken);
                } else {
                    self.carried.retain(|carried| *carried > called.seen);
                }
            }
            Body::MessageAssistant(message) => {
                self.queued.retain(|queued| *queued > message.seen);
                self.carried.retain(|carried| *carried > message.seen);
            }
            // 压缩替代到了带上了的那几句：摘要里有它们。排着的照旧不管（一直是这样，以前的日志照它写）。
            Body::ContextCompacted(compacted) if event.turn.is_some() => {
                self.carried.retain(|carried| *carried > compacted.upto);
            }
            _ => {}
        }
    }
}
