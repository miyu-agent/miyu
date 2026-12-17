//! 常驻的事实（施工 KF-1，`internal/blueprint/kernel/request.md`「事实」第 8 条）：扩展交的事实带 `keep` 的，压缩、清空以后
//! 照边界事实的规矩再注入一次；记的时候一个会话最多 [`STANDING_MOST`] 种。哪几块常驻由有效历史另记的表算
//! （`history/kept.rs`），这里只管一个边界上补哪几块、记成谁，和记之前数一数。

use super::Session;
use crate::event::{Body, ContextInjected, Event};
use crate::history::Standing;
use crate::id::{CommandId, FactKind};
use crate::origin::By;
use crate::time::Timestamp;

/// 一个会话最多几种常驻的事实（2026-12-17 主会话定）：每压缩、清空一次都要再发一遍，种数有个顶。
pub const STANDING_MOST: usize = 16;

impl Session {
    /// 这个边界上要补的常驻事实，记下交回：检查点后面没有同一种（同一个 `by`、同一个类别）的才补，尾巴里还在的不补，
    /// 一种只有一块。照它们重复的那一块的序号排，记成那一块的 `by`（不是内核：组装照 `by` 排位置，内核比自己的边界事实
    /// 也只认内核记的），带 `keep`，`cause` 是这一轮的。没用过 `keep` 的会话一块都没有。
    pub(super) fn restand(&mut self, at: Timestamp, cause: Option<CommandId>) -> Vec<Event> {
        let due: Vec<Standing> = self
            .history
            .standing()
            .into_iter()
            .filter(|standing| {
                !self.history.events().iter().any(|event| {
                    event.by == standing.by
                        && matches!(&event.body, Body::ContextInjected(fact) if fact.kind == standing.fact.kind)
                })
            })
            .collect();
        due.into_iter()
            .map(|standing| {
                let body = Body::ContextInjected(standing.fact);
                self.record(at, standing.by, cause.clone(), body)
            })
            .collect()
    }

    /// `by` 照先后记下 `facts` 会不会多出第 [`STANDING_MOST`] 种以上的常驻事实：会的交回是第几块（从 0 数）。从这时常驻的
    /// 几种数起，带 `keep` 的新一种加一，不带的撤掉一种减一。
    pub(super) fn overstanding(&self, by: &By, facts: &[ContextInjected]) -> Option<usize> {
        let mut kinds: Vec<(By, FactKind)> = self
            .history
            .standing()
            .into_iter()
            .map(|standing| (standing.by, standing.fact.kind))
            .collect();
        for (index, fact) in facts.iter().enumerate() {
            let at = kinds
                .iter()
                .position(|(who, kind)| who == by && kind == &fact.kind);
            match (fact.keep, at) {
                (true, None) => kinds.push((by.clone(), fact.kind.clone())),
                (false, Some(at)) => {
                    kinds.remove(at);
                }
                _ => {}
            }
            if kinds.len() > STANDING_MOST {
                return Some(index);
            }
        }
        None
    }
}
