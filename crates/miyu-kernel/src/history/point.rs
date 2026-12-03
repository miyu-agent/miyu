//! 撤到最近一句（施工 UN-2，`internal/blueprint/kernel/history.md`「撤到最近一句」）：最后一轮里你中途说的、她已经听到的
//! 最近一句话，撤销从它撤起，不整轮撤。
//!
//! 照有效历史认，纯逻辑：
//!
//! - 只认人亲口说的话（`said_by_the_person`），带着这一轮编号的：开这一轮的那一句不带（空闲时说的）或者带上一轮的（排着接
//!   过来的），不算中途的。别的会话、后台任务、定时触发交来的不当边界。
//! - 「听到了」同上一轮还排着的那条判法（`undo.rs` 的 `heard`）：这一轮的请求、回复看到了它；这一轮里的压缩替代到了它，也算
//!   听到了（摘要里有它）。没人听到的（崩了留下的排着的话）不当边界。
//! - 同一次请求一起带上的几句算一句：第一次听到最近那一句的请求，它以前的请求听到第几条为止，那以后到最近那一句之间你说的
//!   都一起撤。
//! - 从哪一条起撤：这一轮里那几句的第一句以后，第一个看到它的请求（暂停着没发出去的那一次也算）、回复或者压缩。它和它以后
//!   这一轮的事件都撤；那几句和它之间的留着：工具结果答的是留着的回复里的调用（请求发出去以前结果都到齐了），回复是在那几句
//!   以前发出去的请求的（她正出字时你说的）。
//!
//! 找不到这样的一句，就照旧撤整轮。

use super::History;
use super::undo::heard;
use crate::event::{Body, Event, said_by_the_person};
use crate::id::{Seq, TurnId};

/// 撤到最近一句的那一截：照它写 `turn.reverted` 的 `from`、`messages`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    /// 这一轮从第几条起撤。
    pub from: Seq,
    /// 跟着撤、放回输入框的那几句人话，照先后，都在 `from` 以前。
    pub messages: Vec<Seq>,
}

impl History {
    /// 回合 `turn` 里撤到最近一句的那一截；没有中途说的、听到了的话，没有（撤整轮）。
    ///
    /// 只看有效历史里的：检查点在这一轮里的，它替代掉的那几句看不到，内核先读回日志、照留着一切的那一份再找
    /// （`session/revert.rs`）。
    pub fn point(&self, turn: TurnId) -> Option<Point> {
        let events: Vec<&Event> = self
            .checkpoint
            .iter()
            .chain(&self.events)
            .filter(|event| event.turn == Some(turn))
            .collect();
        let said: Vec<Seq> = events
            .iter()
            .filter(|event| said_by_the_person(event))
            .map(|event| event.seq)
            .collect();
        let latest = events.iter().filter_map(|event| listened(event)).max()?;
        let last = *said.iter().rev().find(|seq| **seq <= latest)?;
        let first_heard = events
            .iter()
            .position(|event| listened(event).is_some_and(|seen| seen >= last))?;
        let before = events[..first_heard]
            .iter()
            .filter_map(|event| listened(event))
            .max();
        let first = *said
            .iter()
            .find(|seq| before.is_none_or(|before| **seq > before))?;
        let from = events
            .iter()
            .find(|event| event.seq > first && looked(event).is_some_and(|seen| seen >= first))?
            .seq;
        let messages = said
            .into_iter()
            .filter(|seq| (first..from).contains(seq))
            .collect();
        Some(Point { from, messages })
    }
}

/// 这一条让她听到了第几条为止：请求、回复（同 [`heard`]），压缩替代到哪。
fn listened(event: &Event) -> Option<Seq> {
    match &event.body {
        Body::ContextCompacted(compacted) => Some(compacted.upto),
        _ => heard(event),
    }
}

/// 这一条看到了第几条为止：同 [`listened`]，暂停着没发出去的那一次请求也算（它是为了带上那几句才发的）。
fn looked(event: &Event) -> Option<Seq> {
    match &event.body {
        Body::ModelCalled(called) => Some(called.seen),
        _ => listened(event),
    }
}
