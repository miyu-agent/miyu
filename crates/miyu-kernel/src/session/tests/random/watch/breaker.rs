//! 看守查熔断（`internal/blueprint/compaction.md` 第十条、第二条第 5 条，施工 6-6 上），照看守自己记下的日志算，不看会话：
//!
//! - 摘要请求的 `model.called` 带 `compaction: auto`，主请求的不带；
//! - 自动压缩出错结束的回合，最近一次压缩以后数到 3，出错的那条和 `turn.ended` 中间夹一条暂停（`failures` 3）；
//!   不到 3、已经暂停着的，不夹；
//! - 每次压缩的 `refills` 照上一次压缩所在的回合算：第 3 个回合以内、上一次又没腾出地方的（施工 CT-6）是上一次的加一；到了几次都不写
//!   暂停；
//! - 没有「压缩停住、请求没发」的 `model.called`（施工 CT-6）；
//! - 换了模型的，写在最近一次换模型前面的暂停、失败不再算（施工 8-10，`watch/configure.rs`）。

use super::*;
use crate::event::{CompactTrigger, CompactionPaused, ContextCompacted, ModelCalled, PauseReason};

/// 随机测试的熔断的数（`random/compacting.rs`）。
/// 连着几次压完很快又到线，放得下的就先不压。
const REFILLS: u32 = 2;
const FAILURES: u32 = 3;
const TURNS: usize = 8;

impl Watch {
    /// 还算数的事件里，最近一次压缩那一条以后写下的：撤掉的、撤回的不算。
    pub(super) fn since_compaction(&self) -> Vec<&Event> {
        let live: Vec<&Event> = self
            .events
            .iter()
            .filter(|event| !self.undo.gone.contains(&event.seq))
            .collect();
        let after = live
            .iter()
            .rposition(|event| matches!(event.body, Body::ContextCompacted(_)));
        live[after.map_or(0, |k| k + 1)..].to_vec()
    }

    /// 暂停着：最近一次压缩以后、最近一次换模型以后写下了暂停（换模型解除暂停，施工 8-10）。
    pub(super) fn breaker_paused(&self) -> bool {
        self.since_compaction().iter().any(|event| {
            matches!(event.body, Body::CompactionPaused(_)) && self.after_model_change(event.seq)
        })
    }

    /// 最近一次压缩以后，自动压缩出错结束了几轮。
    pub(super) fn breaker_failures(&self) -> u32 {
        // 最近一次压缩是被动的，它所在的那一轮重发还超长，也算（施工 6-7）。
        let passive = self
            .events
            .iter()
            .filter(|event| !self.undo.gone.contains(&event.seq))
            .rev()
            .find_map(|event| match &event.body {
                Body::ContextCompacted(compacted) => Some((compacted.trigger.clone(), event.turn)),
                _ => None,
            })
            .filter(|(trigger, _)| *trigger == Some(CompactTrigger::Overflow))
            .and_then(|(_, turn)| turn);
        let mut count = 0;
        let mut last: Option<&ModelCalled> = None;
        for event in self.since_compaction() {
            match &event.body {
                Body::TurnStarted(_) => last = None,
                Body::ModelCalled(called) => last = Some(called),
                Body::TurnEnded(ended)
                    if ended.reason == EndReason::Error
                        && self.after_model_change(event.seq)
                        && last.is_some_and(|called| {
                            (called.result == CallResult::Error
                                && called.compaction == Some(CompactTrigger::Auto))
                                || called.compaction == Some(CompactTrigger::Overflow)
                                    && called.result == CallResult::Error
                                || (passive.is_some()
                                    && event.turn == passive
                                    && called.compaction.is_none()
                                    && called.error.as_ref().is_some_and(|error| {
                                        error.class == ErrorClass::ContextTooLong
                                    }))
                        }) =>
                {
                    count += 1;
                }
                _ => {}
            }
        }
        count
    }

    /// 这次压缩该写的 `refills`：上一次压缩所在的回合算第 1 个，这一轮是第 3 个以内的，是上一次的加一。
    pub(super) fn expected_refills(&self) -> Option<u32> {
        let live: Vec<&Event> = self
            .events
            .iter()
            .filter(|event| !self.undo.gone.contains(&event.seq))
            .collect();
        let (previous_turn, previous) = live.iter().rev().find_map(|event| match &event.body {
            Body::ContextCompacted(compacted) => Some((event.turn?, compacted.refills)),
            _ => None,
        })?;
        let current = self.open_turn();
        let later = live
            .iter()
            .filter(|event| {
                matches!(event.body, Body::TurnStarted(_))
                    && event.seq > previous_turn.started()
                    && event.seq <= current.started()
            })
            .count();
        (later < TURNS && !self.made_room()).then(|| previous.unwrap_or(0) + 1)
    }

    /// 最近一次压缩腾出了地方（施工 CT-6）：压完第一次说完了的主请求报的不超过压缩线的八成；被动压缩的，有说完了的就是。
    fn made_room(&self) -> bool {
        let passive = self
            .events
            .iter()
            .filter(|event| !self.undo.gone.contains(&event.seq))
            .rev()
            .find_map(|event| match &event.body {
                Body::ContextCompacted(compacted) => Some(compacted.trigger.clone()),
                _ => None,
            })
            .is_some_and(|trigger| trigger == Some(CompactTrigger::Overflow));
        let mut answered =
            self.since_compaction()
                .into_iter()
                .filter_map(|event| match &event.body {
                    Body::ModelCalled(called)
                        if called.result == CallResult::Ok
                            && !called.aside()
                            && called.compaction.is_none() =>
                    {
                        Some(called)
                    }
                    _ => None,
                });
        if passive {
            return answered.next().is_some();
        }
        // 只看第一次说完了的；没报用量、报全 0 的不知道，算没腾出。
        let (Some(line), Some(usage)) = (
            self.line(),
            answered.next().and_then(|called| called.usage.as_ref()),
        ) else {
            return false;
        };
        let context = usage
            .context
            .filter(|context| *context > 0)
            .unwrap_or_else(|| usage.total());
        context > 0 && context * 5 <= line * 4
    }

    /// 发了摘要请求：暂停着的，只有放不下了才发（施工 CT-6）。
    pub(super) fn breaker_summary_called(&mut self) {
        if self.breaker_paused() {
            self.seen_paths.insert("暂停着放不下照样压");
            self.compactions.unhurried = true;
        }
    }

    /// 一条 `model.called` 带不带 `compaction`：摘要请求的带 `auto`，手动压缩那一轮的带 `manual`（施工 6-8），主请求的
    /// 不带。
    pub(super) fn breaker_called(&mut self, called: &ModelCalled) {
        let expected = self
            .summary_seen(called.seen)
            .then(|| self.summary_trigger());
        assert_eq!(called.compaction, expected, "种子 {}", self.seed);
    }

    /// 压缩停住、明知放不下不发的那一条（施工 6-6 上），CT-6 起不再写。
    pub(super) fn never_refused(&self, called: &ModelCalled) {
        assert!(
            called
                .error
                .as_ref()
                .is_none_or(|error| error.class != ErrorClass::CompactionPaused),
            "种子 {}：压缩停住，请求没发",
            self.seed
        );
    }

    /// 摘要请求出了不再来的错：后面要么紧跟着出错的回合结束，要么先夹一条连续失败的暂停。交回后面那一条去掉暂停以后
    /// 的样子，好照原来的规矩查。
    pub(super) fn breaker_failed<'a>(&mut self, events: &'a [Event], k: usize) -> Option<&'a Body> {
        let seed = self.seed;
        let after = events.get(k + 1).map(|event| &event.body);
        let ends = |body: Option<&Body>| matches!(body, Some(Body::TurnEnded(ended)) if ended.reason == EndReason::Error);
        let paused = matches!(after, Some(Body::CompactionPaused(_)));
        let next = events.get(k + 2).map(|event| &event.body);
        // 再来的不算失败：后面既不是暂停，也不是出错的回合结束。
        if !paused && !ends(after) {
            return after;
        }
        // 手动压缩的失败不数（施工 6-8）。
        if self.manual_turn().is_some() {
            self.seen_paths.insert("手动压缩失败不数");
        }
        let expected = self.manual_turn().is_none()
            && !self.breaker_paused()
            && self.breaker_failures() + 1 >= FAILURES;
        assert_eq!(
            paused,
            expected,
            "种子 {seed}：第 {} 次自动压缩失败，暂停该不该夹",
            self.breaker_failures() + 1
        );
        if paused {
            assert!(ends(next), "种子 {seed}：暂停后面紧跟着出错的回合结束");
            return next;
        }
        after
    }

    /// 追加了一条暂停：内核写的、在开着的回合里。只有连续失败的，照上面查过了。
    pub(super) fn pause_appended(&mut self, event: &Event, paused: &CompactionPaused) {
        let seed = self.seed;
        assert_eq!(event.by, By::Kernel);
        assert_eq!(event.turn, Some(self.open_turn()));
        assert!(!self.breaker_paused(), "种子 {seed}：暂停着又写了一次暂停");
        match &paused.reason {
            PauseReason::Failures => {
                self.seen_paths.insert("连续失败暂停");
                assert_eq!(paused.failures, Some(FAILURES), "种子 {seed}");
            }
            PauseReason::TooLarge => panic!("种子 {seed}：压缩有没有用都不停住（施工 CT-6）"),
            PauseReason::Other(other) => panic!("种子 {seed}：内核写了不认识的原因 {other}"),
        }
    }

    /// 追加了一条压缩：`refills` 对得上。
    pub(super) fn breaker_compacted(&mut self, compacted: &ContextCompacted) {
        let seed = self.seed;
        // 手动的不算压完很快又到线（施工 6-8）。
        let expected = match self.manual_turn() {
            Some(_) => None,
            None => self.expected_refills(),
        };
        // 发摘要请求那一刻定的，写的时候换了限额的照那时的（施工 CT-6）。
        let then = self
            .compactions
            .decided
            .as_ref()
            .map(|(_, refills)| *refills);
        let expected = match then {
            Some(then) if self.manual_turn().is_none() && compacted.refills == then => then,
            _ => expected,
        };
        if expected.is_some() {
            self.seen_paths.insert("压完很快又到线");
        }
        // 光换清单的没有摘要请求，在这里认暂停。
        if self.breaker_paused() || expected.is_some_and(|refills| refills >= REFILLS) {
            self.compactions.unhurried = true;
        }
        assert_eq!(compacted.refills, expected, "种子 {seed}：refills 不对");
    }
}
