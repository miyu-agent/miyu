//! 看守照规矩算摘要该替代到哪（`internal/blueprint/compaction.md` 第三条第 2 条、第六条第 3 条）。

use super::cut::{cut_at, expected_tail};
use super::*;

impl Watch {
    /// 第 `seen` 条是最近那次没写成的摘要请求的 N，到第 `now` 条中间没有人的话、她的回复和工具的结果。
    pub(super) fn same_stretch(&self, seen: Seq, now: Seq) -> bool {
        self.compactions.latest == Some(seen)
            && seen <= now
            && !self.effective_events().iter().any(|event| {
                event.seq > seen
                    && event.seq <= now
                    && matches!(
                        event.body,
                        Body::MessageUser(_) | Body::MessageAssistant(_) | Body::ToolResult(_)
                    )
            })
    }

    /// 看守照规矩算的 N：这一轮要回应的话（以前的回合里的请求、这一轮的回复都没看到过的人的消息；这一轮还没有回复的，
    /// 加上触发它的那一条）里最早的那条当边界，N 是它前面那一条；没有的，是最后一条。不比上一次的 `upto` 晚、前面
    /// 没有能压的，不压。
    pub(super) fn expected_upto(&mut self, keep_last: bool, seen: Seq) -> Option<Seq> {
        let effective = self.effective_events();
        let turn = self.open_turn();
        let replied = effective.iter().any(|event| {
            event.turn == Some(turn) && matches!(event.body, Body::MessageAssistant(_))
        });
        let trigger = effective
            .iter()
            .find_map(|event| match &event.body {
                Body::TurnStarted(opened) if event.seq == turn.started() => opened.trigger,
                _ => None,
            })
            .filter(|_| !replied);
        // 被动压缩（施工 6-7）没有线也压，预算照策略的 30。
        let budget = match self.line() {
            Some(line) => Some((line / 4).min(30)),
            None if keep_last => Some(30),
            None => None,
        };
        let last = seq(self.last());
        // 自动压缩的（施工 CT-6）：最后一组比预算大也留，留下的不超过压缩线的五分之三；再大的，光压前面的就放得下的照样留。
        if !keep_last && let Some(line) = self.line() {
            let kept = self.expected_cut(turn.started(), trigger, budget, true, last);
            let price = crate::estimate::Flat {
                image: 50,
                file: 50,
            };
            let size = |upto: Seq| -> u64 {
                self.rendered_order()
                    .iter()
                    .filter(|event| event.seq > upto)
                    .map(|event| crate::estimate::event(event, &price))
                    .sum()
            };
            if let Some(upto) = kept.filter(|upto| size(*upto) <= line / 5 * 3 || *upto == seen) {
                self.seen_paths.insert("没看过的留着");
                return Some(upto);
            }
            // 连她还没看过的一起压的，只能是整份放不下了。
            if self.unread_before(last) {
                self.seen_paths.insert("没看过的也压掉");
                self.compactions.unhurried = true;
            }
        }
        if !keep_last {
            return self.expected_cut(turn.started(), trigger, budget, false, last);
        }
        // 被动压缩至少留最后一组；前面没什么可压的、压过前面还放不下的，连它一起压（施工 CT-6）。
        let whole = self.expected_cut(turn.started(), trigger, budget, false, last);
        if self.passive_squeezed() {
            return whole;
        }
        let kept = self.expected_cut(turn.started(), trigger, budget, true, last);
        let price = crate::estimate::Flat {
            image: 50,
            file: 50,
        };
        let (before, after) = self
            .rendered_order()
            .iter()
            .map(|event| (event.seq, crate::estimate::event(event, &price)))
            .fold((0u64, 0u64), |(before, after), (seq, size)| {
                if kept.is_some_and(|kept| seq <= kept) {
                    (before + size, after)
                } else {
                    (before, after + size)
                }
            });
        // 不到总共的一成；内核照进请求以后的样子估，放宽一倍。
        let little = before <= after / 4;
        if whole == Some(seen) && (kept.is_none() || little) {
            return whole;
        }
        kept
    }

    /// 有没有她还没看过的工具结果：最近一次说完了的主请求看到的那一条后面、第 `last` 条及以前的。
    pub(super) fn unread_before(&self, last: Seq) -> bool {
        let effective = self.effective_events();
        let seen = effective.iter().rev().find_map(|event| match &event.body {
            Body::ModelCalled(called)
                if called.result == CallResult::Ok
                    && called.compaction.is_none()
                    && called.purpose.is_none() =>
            {
                Some(called.seen)
            }
            _ => None,
        });
        effective.iter().any(|event| {
            matches!(event.body, Body::ToolResult(_))
                && event.seq <= last
                && seen.is_none_or(|seen| event.seq > seen)
        })
    }

    /// 照 `started` 那一轮算 N（施工 6-8 从上面拆出来，手动压缩照还没开的那一轮算）：以前的请求（`started` 以前的
    /// `model.called`）、回复都没看到过的人的消息里最早的那条，和 `trigger`，当边界，N 是它前面那一条；没有的，是
    /// `last`。尾巴的预算是 `budget`，没有的不留尾巴；`keep_last` 是最后一组比预算大也留（被动压缩）。不比上一次的
    /// `upto` 晚、前面没有能压的，没有。
    pub(in super::super) fn expected_cut(
        &mut self,
        started: Seq,
        trigger: Option<Seq>,
        budget: Option<u64>,
        keep_last: bool,
        last: Seq,
    ) -> Option<Seq> {
        let effective = self.effective_events();
        let asked_before = effective
            .iter()
            .rev()
            .filter(|event| event.seq < started)
            .find_map(|event| match &event.body {
                // 回顾这类辅助请求不算（施工 3-8 四补）。
                Body::ModelCalled(called) if !called.aside() => Some(called.seen),
                _ => None,
            });
        let answered = effective.iter().rev().find_map(|event| match &event.body {
            Body::MessageAssistant(reply) => Some(reply.seen),
            _ => None,
        });
        let floor = asked_before.max(answered);
        // 还没听到的回报也算这一轮要回应的（施工 7-8），空了的通知一样（施工 C-6）。
        let unanswered = effective
            .iter()
            .find(|event| {
                matches!(
                    event.body,
                    Body::MessageUser(_)
                        | Body::JobReported(_)
                        | Body::ChildReported(_)
                        | Body::PeerIdle(_)
                ) && floor.is_none_or(|f| event.seq > f)
            })
            .map(|event| event.seq);
        let mut upto = match unanswered.into_iter().chain(trigger).min() {
            Some(boundary) => seq(boundary.get() - 1),
            None => last,
        };
        let ordered = self.rendered_order();
        // 留尾巴：尾巴只会让 N 往前挪。
        if let Some(tail) = budget.and_then(|budget| expected_tail(&ordered, budget, keep_last))
            && tail < upto
        {
            self.seen_paths.insert("留了尾巴");
            upto = tail;
        }
        // 一组不拆：落在回复和它的结果之间的，退到回复前面；切出来的前一段要是投影的开头一段。照到不动为止。
        loop {
            let before = upto;
            if let Some(reply) = ordered
                .iter()
                .filter_map(|event| match &event.body {
                    Body::ToolResult(result) if event.seq > upto => Some(result.call_id.message()),
                    _ => None,
                })
                .filter(|reply| *reply <= upto)
                .min()
            {
                self.seen_paths.insert("一组不拆");
                upto = seq(reply.get() - 1);
            }
            if !cut_at(&ordered, upto) {
                self.seen_paths.insert("切不开往前退");
                let first = ordered.iter().position(|event| event.seq > upto).unwrap();
                let lowest = ordered[first..]
                    .iter()
                    .map(|event| event.seq)
                    .min()
                    .unwrap();
                upto = seq(lowest.get() - 1);
            }
            if upto == before {
                break;
            }
        }
        if self.compactions.upto().is_some_and(|last| upto <= last) {
            return None;
        }
        effective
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
