//! 撤销、恢复（终端蓝图 `tui.md`「正文」）：撤掉的几轮藏起来，别处来的话不跟着藏；另起一条撤销说明，停掉了哪些任务记在
//! 它上面。恢复时这一次藏起来的显示回来，最近那一条撤销说明藏起来。施工 U-1 起撤销不再改回文件，说明上不提文件。
//!
//! 撤到最近一句的（施工 UN-2，`view.md`「撤销」）：第一轮只藏撤掉的那一截——跟着撤的那几句人话，和那一轮里序号不小于
//! `from` 的条目。条目照编号认是哪一条事件引出的：回复里的一块（工具那一步也是）照它的 `seen`，`seen` 不小于那几句的第一句
//! 的，就是听到它以后的回复；压缩那一条照它落盘的序号；别的照编号里的序号。

use miyu_kernel::event::{Event, Span, TurnReverted, TurnUnreverted};
use miyu_kernel::id::Seq;

use super::Projector;
use crate::entry::{Body, Entry, EntryId};
use crate::notice::Notice;

impl Projector {
    /// 撤掉了几轮（或者最后一轮的一截）。
    pub(super) fn reverted(&mut self, event: &Event, reverted: &TurnReverted) {
        let span = reverted.span();
        let said = self.first_said(span);
        let ids: Vec<EntryId> = self
            .entries
            .iter()
            .filter(|entry| !entry.hidden && self.covers(span, entry))
            .map(|entry| entry.id.clone())
            .collect();
        self.hide(ids.clone(), true);
        let id = EntryId::event(event.seq);
        self.notice(
            id.clone(),
            event.at,
            Notice::Reverted {
                turns: reverted.turns.clone(),
                said,
                jobs: Vec::new(),
            },
        );
        self.reverted = Some(id.clone());
        self.undone.push((id, ids));
    }

    /// 恢复了最近一次撤掉的：那一次藏起来的显示回来。从半路投影、没见过那一次撤销的，照它管到的范围显示回来。
    pub(super) fn unreverted(&mut self, unreverted: &TurnUnreverted) {
        let ids = match self.undone.pop() {
            Some((_, ids)) => ids,
            None => self
                .entries
                .iter()
                .filter(|entry| self.covers(unreverted.span(), entry))
                .map(|entry| entry.id.clone())
                .collect(),
        };
        self.hide(ids, false);
        if let Some(id) = self.reverted.take() {
            self.hide(vec![id], true);
        }
    }

    /// 这一条跟着撤：别处来的话不算；讲到撤的那几轮的回顾也算（整轮撤的）。
    fn covers(&self, span: Span<'_>, entry: &Entry) -> bool {
        let first = span.turns.first().copied();
        let whole = |turn: Option<miyu_kernel::id::TurnId>| {
            turn.is_some_and(|t| span.turns.contains(&t) && (!span.partial() || Some(t) != first))
        };
        match &entry.body {
            Body::User(user) if !said_by_the_person(user) => false,
            Body::Notice(Notice::Recap { covers, .. }) if whole(*covers) => true,
            _ if whole(entry.turn) => true,
            _ if entry.turn.is_none() || entry.turn != first || !span.partial() => false,
            _ => self.in_the_cut(span, entry),
        }
    }

    /// 只撤一截的那一轮里，这一条在撤掉的那一截里（施工 UN-2）。
    fn in_the_cut(&self, span: Span<'_>, entry: &Entry) -> bool {
        let (Some(from), Some(said)) = (span.from, span.messages.first().copied()) else {
            return false;
        };
        let id = entry.id.as_str();
        // 回复里的一块（`b<seen>.<块号>`）、它们那一段（`g<seen>.<块号>`）：听到那几句以后的回复。
        if let Some(rest) = id.strip_prefix('b').or_else(|| id.strip_prefix('g')) {
            return number(rest).is_some_and(|seen| seen >= said);
        }
        let seq = match id.chars().next() {
            Some('c') => self.landed.get(&entry.id).copied(),
            Some('m' | 'e' | 's') => number(&id[1..]),
            _ => None,
        };
        seq.is_some_and(|seq| seq >= from || span.messages.contains(&seq))
    }

    /// 撤掉的第一句人话的头一行：撤到最近一句的是跟着撤的第一句，整轮撤的是第一轮里人说的第一句。
    fn first_said(&self, span: Span<'_>) -> Option<String> {
        let first = *span.turns.iter().min()?;
        let wanted = |entry: &Entry| match span.partial() {
            true => {
                span.messages.first().map(|seq| EntryId::message(*seq)) == Some(entry.id.clone())
            }
            false => entry.turn == Some(first),
        };
        self.entries.iter().find_map(|entry| match &entry.body {
            Body::User(user) if wanted(entry) => {
                user.text.lines().next().map(|line| line.trim().to_string())
            }
            _ => None,
        })
    }
}

/// 编号里字母后面那一截开头的序号：`12`、`12.3` 都是 12。
fn number(rest: &str) -> Option<Seq> {
    rest.split('.').next()?.parse().ok().and_then(Seq::new)
}

/// 撤销跟着藏的人话（同内核的 `said_by_the_person`，`kernel/history.md`「拿走什么」）：人在本机说的；人建的定时交进来、
/// 带着人敲的那一行的（人敲 `/loop` 当场开的第一轮，施工 FX-15）。别处来的话不跟着藏。
fn said_by_the_person(user: &crate::entry::User) -> bool {
    match &user.from {
        None => true,
        Some(sender) => {
            user.command.is_some()
                && matches!(&sender.by, miyu_kernel::origin::By::Schedule(schedule) if schedule.person)
        }
    }
}
