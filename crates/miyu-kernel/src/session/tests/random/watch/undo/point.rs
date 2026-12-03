//! 看守自己找最近那一句（施工 UN-2，同 `kernel/history.md`「撤到最近一句」）：和内核的 `history/point.rs` 分开写，照整份日志
//! 找，撤一截拿走的照 `Span::covers` 记。

use super::super::*;
use crate::event::{ErrorClass, TurnReverted, said_by_the_person};

impl Watch {
    /// 不写回合编号的撤销该记的那一条：照 [`Watch::point_of`] 撤最后一轮的一截，找不到的整轮撤（施工 UN-2）。
    pub(in super::super) fn picked(&mut self, turn: TurnId) -> TurnReverted {
        match self.point_of(turn) {
            Some((from, messages)) => TurnReverted {
                turns: vec![turn],
                from: Some(from),
                messages,
            },
            None => TurnReverted::whole(vec![turn]),
        }
    }

    /// 看守自己照整份日志找最近那一句（施工 UN-2，同 `kernel/history.md`「撤到最近一句」）：回合 `turn` 里还没撤掉的事件，
    /// 人亲口说的、带着这一轮编号的话里，有请求、回复、压缩听到了的最后一句；第一次听到它的那一条以前听到第几条为止，那以后
    /// 说的到它都算一句；从第一句以后第一条看到它的请求（暂停着的也算）、回复、压缩起撤。
    pub(in super::super) fn point_of(&mut self, turn: TurnId) -> Option<(Seq, Vec<Seq>)> {
        let gone = &self.undo.gone;
        let events: Vec<&Event> = self
            .events
            .iter()
            .filter(|event| event.turn == Some(turn) && !gone.contains(&event.seq))
            .collect();
        let saw = |event: &Event, paused_too: bool| match &event.body {
            Body::ModelCalled(called)
                if !paused_too
                    && called
                        .error
                        .as_ref()
                        .is_some_and(|error| error.class == ErrorClass::CompactionPaused) =>
            {
                None
            }
            Body::ModelCalled(called) => Some(called.seen),
            Body::MessageAssistant(reply) => Some(reply.seen),
            Body::ContextCompacted(compacted) => Some(compacted.upto),
            _ => None,
        };
        let mut said: Vec<Seq> = Vec::new();
        let mut last = None;
        for event in &events {
            if said_by_the_person(event) {
                said.push(event.seq);
            }
            if let Some(seen) = saw(event, false) {
                last = said
                    .iter()
                    .rev()
                    .find(|seq| **seq <= seen)
                    .copied()
                    .max(last);
            }
        }
        let last = last?;
        let mut before = None;
        for event in &events {
            match saw(event, false) {
                Some(seen) if seen >= last => break,
                Some(seen) => before = Some(seen).max(before),
                None => {}
            }
        }
        let first = *said
            .iter()
            .find(|seq| before.is_none_or(|before| **seq > before))?;
        let from = events
            .iter()
            .find(|event| event.seq > first && saw(event, true).is_some_and(|seen| seen >= first))?
            .seq;
        let messages: Vec<Seq> = said
            .into_iter()
            .filter(|seq| (first..from).contains(seq))
            .collect();
        self.seen_paths.insert("找到了最近一句");
        if messages.len() > 1 {
            self.seen_paths.insert("一起带上的几句一起撤");
        }
        Some((from, messages))
    }

    /// 只撤一截的拿走的（施工 UN-2）：那一轮里序号不小于 `from` 的，和跟着撤的那几句。已经拿走了的不算。
    pub(super) fn cut_by(&self, reverted: &TurnReverted) -> BTreeSet<Seq> {
        self.events
            .iter()
            .filter(|event| reverted.span().covers(event.turn, event.seq))
            .map(|event| event.seq)
            .filter(|seq| !self.undo.gone.contains(seq))
            .collect()
    }
}
