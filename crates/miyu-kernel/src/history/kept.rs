//! 有效历史另记的一张表：常驻的事实（施工 KF-1，`internal/blueprint/kernel/history.md`「常驻的事实」）。
//!
//! 扩展交的事实带 `keep` 的，压缩、清空以后内核要照原样再注入一次（`kernel/request.md`「事实」第 8 条）。那一条会被压缩换掉，
//! 所以另记一张表：压缩不丢，撤销、恢复只改「撤掉了没有」，同包的状态（`states.rs`）。一种是同一个 `by`、同一个类别，和内核
//! 比它自己的边界事实一样；最近一块没撤掉的带 `keep` 就常驻，不带就是撤回。只记带 `keep` 的和记过的那几种的撤回：没用过
//! `keep` 的会话这张表是空的。

use super::mark::Mark;
use crate::event::{Body, ContextInjected, Event, Span};
use crate::id::{FactKind, Seq};
use crate::origin::By;

/// 记下的每一块，照先后。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Kept {
    noted: Vec<Noted>,
}

/// 记下的一块。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Noted {
    /// 谁注入的：和类别一起算一种。
    by: By,
    /// 那一块；不带 `keep` 的（撤回）只用它的类别。
    fact: ContextInjected,
    /// 记它的那一条、被几次撤销盖着：撤掉了的不算。
    mark: Mark,
}

/// 一块常驻的事实（[`super::History::standing`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// 它是第几条记下的：几块照它排，补的时候照它的先后。
    pub seq: Seq,
    /// 谁注入的：补的那一块照记成它。
    pub by: By,
    /// 那一块，带 `keep`。
    pub fact: ContextInjected,
}

impl Kept {
    /// 记下这一条带来的变化：带 `keep` 的事实记下；不带的、这一种记过的记下（撤回）；撤销、恢复照范围标。
    pub(super) fn note(&mut self, event: &Event) {
        match &event.body {
            Body::ContextInjected(fact) if fact.keep || self.known(&event.by, &fact.kind) => {
                self.noted.push(Noted {
                    by: event.by.clone(),
                    fact: fact.clone(),
                    mark: Mark::of(event),
                });
            }
            Body::TurnReverted(reverted) => self.mark(reverted.span(), true),
            Body::TurnUnreverted(unreverted) => self.mark(unreverted.span(), false),
            _ => {}
        }
    }

    /// 常驻的几块：每一种最近一块没撤掉的带 `keep` 的，照它的序号排。
    pub(super) fn standing(&self) -> Vec<Standing> {
        let mut latest: Vec<&Noted> = Vec::new();
        for noted in self.noted.iter().filter(|noted| !noted.mark.undone()) {
            match latest
                .iter_mut()
                .find(|kind| kind.by == noted.by && kind.fact.kind == noted.fact.kind)
            {
                Some(kind) => *kind = noted,
                None => latest.push(noted),
            }
        }
        let mut standing: Vec<Standing> = latest
            .into_iter()
            .filter(|noted| noted.fact.keep)
            .map(|noted| Standing {
                seq: noted.mark.seq(),
                by: noted.by.clone(),
                fact: noted.fact.clone(),
            })
            .collect();
        standing.sort_by_key(|standing| standing.seq);
        standing
    }

    /// 这一种记过（带 `keep` 的、撤回的都算，撤掉了的也算：恢复了又要它）。
    fn known(&self, by: &By, kind: &FactKind) -> bool {
        self.noted
            .iter()
            .any(|noted| &noted.by == by && &noted.fact.kind == kind)
    }

    /// 撤销、恢复管到的那一截里记的，记下多被盖了一次、少被盖了一次。
    fn mark(&mut self, span: Span<'_>, undo: bool) {
        for noted in &mut self.noted {
            noted.mark.note(span, undo);
        }
    }
}
