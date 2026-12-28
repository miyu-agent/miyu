//! 压到哪、要不要先压（`internal/blueprint/compaction.md` 第二条、第三条第 2 条）：留尾巴、她还没看过的工具结果、这一轮要回应的话。

use super::cut::{settle, tail_upto};
use crate::estimate::Price;
use crate::event::{Body, CallResult, Event};
use crate::id::Seq;
use crate::request::Request;
use crate::session::Session;

/// 最后一组不超过压缩线的几分之几，到线当场压也留着（[`Session::last_kept`]）：分子、分母。再大的，她还没看过、整份放得下的先发。
const UNREAD: (u64, u64) = (3, 5);

/// 最后一组留着的话（[`Session::last_kept`]）：切在哪，前面能压掉的、留下的各有多少，真值的口径。
#[derive(Debug, Clone, Copy)]
pub(in crate::session) struct LastKept {
    pub(in crate::session) upto: Seq,
    pub(in crate::session) before: u64,
    pub(in crate::session) kept: u64,
}

impl Session {
    /// 这一次主请求发之前要不要先压（`compaction.md` 第二条）：用量过了压缩线，而且有得压，交回替代到哪和压缩前的
    /// 用量。策略里没有压缩、没交限额、没有窗口的，不主动压；这一步已经压过的，照发。暂停着的由熔断先拦下（`breaker.rs`）。
    pub(in crate::session) fn compaction_due(&self, request: &Request) -> Option<(Seq, u64)> {
        if self.turn.as_ref()?.compacted {
            return None;
        }
        let compaction = self.policy.compaction.as_ref()?;
        let line = self.line()?;
        let price = self.price()?;
        let used = self.used(request)?;
        if used <= line {
            return None;
        }
        let budget = compaction.tail.min(line / 4);
        let least = line / 10;
        let last = self.last_kept(budget, &price);
        let unread = self.unread(None);
        match last {
            // 前面没什么可压的，压了也腾不出地方：放得下就先发。
            Some(last) if last.before < least && self.fits(request) => None,
            Some(last) if last.before >= least && last.kept <= line / UNREAD.1 * UNREAD.0 => {
                Some((last.upto, used))
            }
            // 她还没看过的太大，留着压完马上又满：整份放得下的先发，让她看，下一步再压。
            _ if unread && self.fits(request) => None,
            // 整份放不下、光压前面的就放得下的，照样留着。
            Some(last)
                if unread && last.before >= least && self.fits_without(request, last.before) =>
            {
                Some((last.upto, used))
            }
            _ => Some((self.compaction_upto(budget, &price, false)?, used)),
        }
    }

    /// 最后一组比尾巴的预算大、也照样留着的切点，和它前面、它自己各有多少（施工 CT-6，2026-12-29 项目主人定）：回合中途压的，它是她还没
    /// 看过的工具结果，压掉了她一眼都没看到。
    pub(in crate::session) fn last_kept(&self, budget: u64, price: &dyn Price) -> Option<LastKept> {
        let upto = self.compaction_upto(budget, price, true)?;
        let weigh = self.weigh(&self.history, price);
        let (mut before, mut kept) = (0u64, 0u64);
        for event in self.history.events() {
            let side = if event.seq > upto {
                &mut kept
            } else {
                &mut before
            };
            *side = side.saturating_add(weigh.event(event));
        }
        let scale = self.scale();
        Some(LastKept {
            upto,
            before: scale.apply(before),
            kept: scale.apply(kept),
        })
    }

    /// 第 `upto` 条为止（没交的是全部）有没有她还没看过的工具结果（施工 CT-6）：最近一次说完了的主请求看到的那一条后面的。请求出了错的
    /// 不算看过。
    pub(in crate::session) fn unread(&self, upto: Option<Seq>) -> bool {
        let events = self.history.events();
        let seen = events.iter().rev().find_map(|event| match &event.body {
            Body::ModelCalled(called)
                if called.result == CallResult::Ok
                    && !called.aside()
                    && called.compaction.is_none() =>
            {
                Some(called.seen)
            }
            _ => None,
        });
        events.iter().any(|event| {
            matches!(event.body, Body::ToolResult(_))
                && seen.is_none_or(|seen| event.seq > seen)
                && upto.is_none_or(|upto| event.seq <= upto)
        })
    }

    /// 替代到第 `before` 条和第 `now` 条是不是同一段：中间没有人的话、她的回复和工具的结果。
    pub(in crate::session) fn same_stretch(&self, before: Seq, now: Seq) -> bool {
        let between = |event: &&Event| event.seq > before && event.seq <= now;
        before <= now
            && !self.history.events().iter().filter(between).any(|event| {
                matches!(
                    event.body,
                    Body::MessageUser(_) | Body::MessageAssistant(_) | Body::ToolResult(_)
                )
            })
    }

    /// 替代到哪（`compaction.md` 第三条第 2 条）：尾巴一组一组地留，不超过 `budget`（[`tail_upto`]）；这一轮要回应的话
    /// 里最早的那条当边界，至多替代到它前面那一条；一组不拆，切出来的是投影的开头一段（[`settle`]）。前面没有能压的，不压。
    ///
    /// 这一轮要回应的话：以前的回合里的请求没看到过、这一轮的回复也没看到过的人的消息和回报（施工 7-8：还没听到的回报
    /// 不压进摘要）；这一轮还没有回复的，加上触发它的那一条（请求出错、没回复的，她没真看到）。`keep_last` 是被动压缩
    /// （施工 6-7）：最后一组比预算大也留。
    pub(in crate::session) fn compaction_upto(
        &self,
        budget: u64,
        price: &dyn Price,
        keep_last: bool,
    ) -> Option<Seq> {
        let turn = self.turn.as_ref()?;
        let started = turn.id.started();
        let events = self.history.events();
        let replied = events.iter().any(|event| {
            event.turn == Some(turn.id) && matches!(event.body, Body::MessageAssistant(_))
        });
        // 回合开头已经压掉了的（回合中途压过），没有这一条。
        let trigger = events
            .iter()
            .find_map(|event| match &event.body {
                Body::TurnStarted(opened) if event.seq == started => opened.trigger,
                _ => None,
            })
            .filter(|_| !replied);
        self.upto_before(started, trigger, budget, price, keep_last)
    }

    /// 替代到哪，照 `started` 那一轮算（[`Session::compaction_upto`]）：边界是以前的回合里的请求（`started` 以前的
    /// `model.called`）、回复都没看到过的人的消息、回报（施工 7-8）里最早的那条，和 `trigger`（这一轮还没有回复的，触发
    /// 它的那一条）；
    /// 没有边界的，至多到落了盘的最后一条。手动压缩照还没开的那一轮算，没有 `trigger`（施工 6-8，`manual.rs`）。
    pub(in crate::session) fn upto_before(
        &self,
        started: Seq,
        trigger: Option<Seq>,
        budget: u64,
        price: &dyn Price,
        keep_last: bool,
    ) -> Option<Seq> {
        let events = self.history.events();
        let asked_before = events
            .iter()
            .rev()
            .filter(|event| event.seq < started)
            .find_map(|event| match &event.body {
                // 回顾这类辅助请求不是主对话的请求，她没在里面听到什么（施工 3-8 四补）。
                Body::ModelCalled(called) if !called.aside() => Some(called.seen),
                _ => None,
            });
        // 回复的 `seen` 一次比一次大，最后一条看到的最多。
        let answered = events.iter().rev().find_map(|event| match &event.body {
            Body::MessageAssistant(reply) => Some(reply.seen),
            _ => None,
        });
        let floor = asked_before.max(answered);
        // 还没听到的回报也算（施工 7-8，`compaction.md` 第三条第 2 条）：压进摘要，她就只看得到摘要转述的一句。空了的通知
        // 一样（施工 C-6）。
        let unanswered = events
            .iter()
            .find(|event| {
                matches!(
                    event.body,
                    Body::MessageUser(_)
                        | Body::ChildReported(_)
                        | Body::JobReported(_)
                        | Body::JobLines(_)
                        | Body::PeerIdle(_)
                ) && floor.is_none_or(|floor| event.seq > floor)
            })
            .map(|event| event.seq);
        let upto = match unanswered.into_iter().chain(trigger).min() {
            Some(boundary) => Seq::new(boundary.get().checked_sub(1)?)?,
            None => self.stored?,
        };
        let ordered = self.history.ordered();
        // 预算是真值的口径，留尾巴照本地估算数：换成估算的口径再比（施工 CT-2，`estimate::Scale`）。
        let budget = self.scale().unapply(budget);
        let upto = tail_upto(
            &ordered,
            budget,
            &self.weigh(&self.history, price),
            keep_last,
        )
        .map_or(upto, |tail| tail.min(upto));
        let upto = settle(&ordered, upto)?;
        // 不比上一次压缩的 `upto` 晚的，有效历史里那以前的早就替代掉了，这里一条都找不到。
        events
            .iter()
            .any(|event| {
                event.seq <= upto
                    && matches!(
                        event.body,
                        Body::MessageUser(_) | Body::MessageAssistant(_) | Body::ToolResult(_)
                    )
            })
            .then_some(upto)
    }
}
