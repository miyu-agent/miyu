//! 这一次压不压（`internal/blueprint/compaction.md` 第十条、第二条第 5 条，施工 6-6 上、CT-6）：到线就压；连着写不成摘要的（暂停
//! 着）、连着压了都没腾出地方的，还放得下时先不压，放不下照样压。不停住，也不拒发请求。
//!
//! 全从有效历史里、最近一次压缩那一条以后写下的事件算，不另记状态：载入、重启以后和不重启一样；撤掉写着暂停的那一轮，
//! 暂停跟着撤掉；有了新的检查点（手动压缩成功），以前的失败和暂停都写在它前面，不再算。只看序号，不看在不在检查点
//! 后面：失败的那几轮她没真看到的话留在尾巴里（`compaction.md` 第三条第 2 条），那几轮的失败照样在压缩那一条前面。
//! 换了模型的（施工 8-10），写在最近一次换模型前面的暂停、失败也不再算：引用照整份日志算（`configure.rs`），撤掉换模型那
//! 一轮，暂停也不回来。

use super::Session;
use super::compaction::{Bar, Due, Unwritten};
use super::policy::Pause;
use crate::estimate;
use crate::event::{
    Body, CallResult, CompactTrigger, CompactionPaused, EndReason, ErrorClass, Event, ModelCalled,
    PauseReason,
};
use crate::id::CommandId;
use crate::origin::By;
use crate::request::Request;
use crate::time::Timestamp;

/// 发一次主请求至少给回答留多少 token（施工 6-11 三补，2026-10-10 终端界面的会话转来项目主人的意思：还有空间就不停）：和输出
/// 预留取小的。工具调用那几步的回答通常几百 token，整份输出预留（至多 20000）让停下等的点提前了一大截。
const LEAST_OUTPUT: u64 = 4096;

/// 压完以后的上下文不超过压缩线的几分之几，算这次压缩腾出了地方（施工 CT-2，2026-11-27）：分子、分母。压完还在线的八成以上，
/// 下一句话、一次工具结果就又到线，和没压一样。
const HELPED: (u64, u64) = (4, 5);

/// 发主请求之前，熔断这边的结论（[`Session::before_asking`]）。
pub(super) enum Before {
    /// 照发。
    Send,
    /// 先压。
    Compact(Due),
}

impl Session {
    /// 发主请求之前：到线就压。连着压了都没腾出地方的、连着写不成摘要的（暂停着），还放得下的先不压；放不下了照样压，不停住
    /// （施工 CT-6，2026-12-29 项目主人定：「我可以永远一直和 AI 聊下去」）。以前数满几次就不再压，一路涨到放不下，这一轮出错结束。
    pub(super) fn before_asking(&self, request: &Request) -> Before {
        // 自动压缩关着（施工 AC-1）：不判到线、不拦，照发；超出窗口由供应商报，如实报错。
        if self.prepare.auto_off {
            return Before::Send;
        }
        let Some((upto, used)) = self.compaction_due(request) else {
            return Before::Send;
        };
        let refills = self.refills();
        if (self.paused() || self.refilled_too_often(refills)) && self.fits(request) {
            return Before::Send;
        }
        Before::Compact(Due {
            upto,
            used,
            refills,
            trigger: CompactTrigger::Auto,
            instructions: None,
        })
    }

    /// 一次压缩失败、这一轮要出错结束了（第十条第 3、4 条）：连着数到了次数，交回要排在 `turn.ended` 前面的暂停。刚记下
    /// 的那条 `model.called` 还没有 `turn.ended` 跟着，照一次算。`trigger` 是失败的摘要请求是哪一种压缩：手动压缩的失败
    /// 不数（施工 6-8：人就在跟前，看得到）；没有的是被动压完、重发的主请求还超长（施工 6-7），照算。自动的暂停着不发
    /// 摘要请求，走不到这里；暂停着手动压缩失败的，不数，也就不会再写一次暂停。
    pub(super) fn after_failure(
        &mut self,
        at: Timestamp,
        cause: Option<CommandId>,
        trigger: Option<&CompactTrigger>,
    ) -> Option<Event> {
        if trigger.is_some_and(|trigger| !automatic(trigger)) {
            return None;
        }
        // 暂停着的，放不下时照样压（施工 CT-6）：又没压成，不再写一次。
        if self.paused() {
            return None;
        }
        let pause = self.pause_numbers()?;
        let failures = self.failures().saturating_add(1);
        (failures >= pause.failures).then(|| {
            let body = Body::CompactionPaused(CompactionPaused {
                reason: PauseReason::Failures,
                failures: Some(failures),
                entry: None,
            });
            self.record(at, By::Kernel, cause, body)
        })
    }

    /// 换清单看到什么地步（施工 CT-5、CT-6）：再写不成摘要就要暂停的，和连着写不成、换了清单接着干到了次数的，不再赌它。人要的不数。
    pub(super) fn bar(&self, due: &Due) -> Bar {
        let tired = automatic(&due.trigger)
            && self.pause_numbers().is_some_and(|pause| {
                self.failures().saturating_add(1) >= pause.failures
                    || self.unwritten().ahead >= pause.failures
            });
        match tired {
            true => Bar::Tired,
            false => Bar::Enough,
        }
    }

    /// 摘要连着几次没写成（[`Unwritten`]）；换过模型的从头数。
    fn unwritten(&self) -> Unwritten {
        let last = self.unwritten.last;
        let counts = last.is_some_and(|last| self.reference.after_change(last));
        if counts {
            self.unwritten
        } else {
            Unwritten::default()
        }
    }

    /// 又有一次摘要没写成：`behind` 是后台提前压的那一种。
    pub(super) fn not_written(&mut self, behind: bool) {
        let mut unwritten = self.unwritten();
        let count = if behind {
            &mut unwritten.behind
        } else {
            &mut unwritten.ahead
        };
        *count = count.saturating_add(1);
        unwritten.last = Some(self.ledger.next_seq());
        self.unwritten = unwritten;
    }

    /// 写成了一次摘要。后台写成的，都从头数；当场写成的，后台那边停了的再给一次机会，又没写成就接着停。
    pub(super) fn written(&mut self, behind: bool) {
        let most = self
            .pause_numbers()
            .map_or(0, |pause| pause.failures.saturating_sub(1));
        self.unwritten.ahead = 0;
        self.unwritten.behind = if behind {
            0
        } else {
            self.unwritten.behind.min(most)
        };
    }

    /// 后台连着写不成到了次数（施工 CT-6）：不再在后台写，到线了当场写。只许一个并发的供应商，后台那次总和主请求撞上，当场的写得成。
    pub(super) fn stuck_behind(&self) -> bool {
        self.pause_numbers()
            .is_some_and(|pause| self.unwritten().behind >= pause.failures)
    }

    /// 暂停着：最近一次压缩以后、最近一次换模型以后写下了 `context.compaction_paused`，不认识的原因也算。换模型解除暂停
    /// （施工 8-10，第十条第 6 条）：只看写下的先后。以前的版本照「压完很快又满」写的（`too_large`）不算（施工 CT-6）：现在不写它了，
    /// 停住过的会话升级以后自己接着压。
    pub(super) fn paused(&self) -> bool {
        self.since_compaction().any(|event| {
            matches!(&event.body, Body::CompactionPaused(paused)
                if paused.reason != PauseReason::TooLarge)
                && self.reference.after_change(event.seq)
        })
    }

    /// 有效历史里，最近一次压缩那一条以后写下的事件；没压缩过的，全部。
    fn since_compaction(&self) -> impl Iterator<Item = &Event> {
        let after = self.history.checkpoint().map(|checkpoint| checkpoint.seq);
        self.history
            .events()
            .iter()
            .filter(move |event| after.is_none_or(|after| event.seq > after))
    }

    /// 熔断的数；快照里没有的不熔断。
    pub(super) fn pause_numbers(&self) -> Option<Pause> {
        self.policy.compaction.as_ref()?.pause
    }

    /// 这份请求的用量、窗口，和至少要给回答留的（输出预留和 [`LEAST_OUTPUT`] 取小的，施工 6-11 三补）。策略里没有压缩、
    /// 没交限额、没有窗口的，没有。
    fn measure(&self, request: &Request) -> Option<(u64, u64, u64)> {
        let compaction = self.policy.compaction.as_ref()?;
        let limits = self.limits.as_ref()?;
        let window = limits.window?;
        let reserve = estimate::reserve(limits.max_output, compaction.reserve_cap);
        let used = self.used_in(&self.history, request)?;
        Some((used, window, reserve.min(LEAST_OUTPUT)))
    }

    /// 这一次请求放得下：用量加上回答的下限不超过窗口（施工 6-11 补：到线不停，放得下就照发；三补：下限是输出预留和
    /// [`LEAST_OUTPUT`] 取小的，真满了才停）。算不了的当放不下。
    pub(super) fn fits(&self, request: &Request) -> bool {
        self.measure(request)
            .is_some_and(|(used, window, least)| used.saturating_add(least) <= window)
    }

    /// 压掉 `before` 那么多以后放得下（施工 CT-6）：换上的清单、摘要算窗口的一成。
    pub(super) fn fits_without(&self, request: &Request, before: u64) -> bool {
        self.measure(request).is_some_and(|(used, window, least)| {
            used.saturating_sub(before)
                .saturating_add(window / 10)
                .saturating_add(least)
                <= window
        })
    }

    /// 这一次回答至多多少（施工 6-11 三补，[`Request::output_cap`]）：用量加输出预留超过窗口的，是窗口减用量；放得下整份输出
    /// 预留的、算不了的没有，照模型的。至少是回答的下限（[`LEAST_OUTPUT`]，施工 CT-4）：用量估得比窗口还大时，剩下的是 0，供应商不收。
    pub(super) fn output_cap(&self, request: &Request) -> Option<u64> {
        let compaction = self.policy.compaction.as_ref()?;
        let limits = self.limits.as_ref()?;
        let window = limits.window?;
        let reserve = estimate::reserve(limits.max_output, compaction.reserve_cap);
        let used = self.used_in(&self.history, request)?;
        (used.saturating_add(reserve) > window)
            .then(|| window.saturating_sub(used).max(reserve.min(LEAST_OUTPUT)))
    }

    /// 这一次压缩是不是压完很快又到线（第十条第 5 条）：上一个检查点所在的那一轮算第 1 个回合，这一轮在策略的
    /// `turns` 个以内的，是；交回连着的第几次（上一个检查点的加一）。上一次压缩腾出了地方的不是（[`Session::compaction_helped`]，施工
    /// CT-6）：是新进来的东西（读的文件、群里的话、工具的结果）又把它填满了，压缩照常有用，压多少次都不停，下一次从头数。不是的、没有检查点的、快照里没有熔断的数的，没有。
    pub(super) fn refills(&self) -> Option<u32> {
        let pause = self.pause_numbers()?;
        let checkpoint = self.history.checkpoint()?;
        let Body::ContextCompacted(previous) = &checkpoint.body else {
            return None;
        };
        let since = checkpoint.turn?.started();
        let current = self.turn.as_ref()?.id.started();
        let later = self
            .history
            .events()
            .iter()
            .filter(|event| {
                matches!(event.body, Body::TurnStarted(_))
                    && event.seq > since
                    && event.seq <= current
            })
            .count();
        (u32::try_from(later).ok()? < pause.turns && !self.compaction_helped())
            .then(|| previous.refills.unwrap_or(0).saturating_add(1))
    }

    /// 连着压了都没腾出地方、压完很快又到线，到了策略的 `refills` 次（第十条第 5 条）：每一步都压只是白断缓存，等放不下了再压。
    /// 腾出了地方的不算进 `refills`（[`Session::refills`]，施工 CT-6）。
    pub(super) fn refilled_too_often(&self, refills: Option<u32>) -> bool {
        matches!((self.pause_numbers(), refills), (Some(pause), Some(refills)) if refills >= pause.refills)
    }

    /// 最近一次压缩腾出了地方（施工 CT-2）：压完以后第一次说完了的主请求，报的上下文不超过压缩线的 [`HELPED`]。被动压缩的（施工
    /// CT-6），重发答上了就是：供应商原来报放不下，本地的压缩线信不过。不知道的（没有压缩线、压完还没有说完了的主请求、没报用量）
    /// 算没腾出：连着到了次数就停。
    fn compaction_helped(&self) -> bool {
        let Some(checkpoint) = self.history.checkpoint() else {
            return false;
        };
        let after = self.since_compaction().find_map(|event| match &event.body {
            // 写摘要的那一次不是主请求。
            Body::ModelCalled(called)
                if called.result == CallResult::Ok
                    && !called.aside()
                    && called.compaction.is_none() =>
            {
                Some(called)
            }
            _ => None,
        });
        if matches!(&checkpoint.body, Body::ContextCompacted(compacted)
            if compacted.trigger == Some(CompactTrigger::Overflow))
        {
            return after.is_some();
        }
        let Some(line) = self.line() else {
            return false;
        };
        // 用量报全 0 的不知道，同没报的。
        after
            .and_then(|called| estimate::measured(called))
            .is_some_and(|context| {
                context.saturating_mul(HELPED.1) <= line.saturating_mul(HELPED.0)
            })
    }

    /// 最近一次压缩以后，自动压缩失败、出错结束的回合有几个（第十条第 3 条）：`turn.ended` 是 `error`，前面最近的那条
    /// `model.called` 是自动压缩的摘要请求、结果是出错；或者最近一次压缩是这一轮里的被动压缩，重发的主请求还是超长。出错结束的两条路（请求出错、暂停着不发）都紧跟着记一条
    /// `model.called`，最近的那条一定是这一轮的。
    fn failures(&self) -> u32 {
        // 最近一次压缩是被动压缩的，它所在的那一轮：那一轮重发还超长，也算一次失败（施工 6-7）。
        let passive = self
            .history
            .checkpoint()
            .filter(|checkpoint| {
                matches!(&checkpoint.body, Body::ContextCompacted(compacted)
                    if compacted.trigger == Some(CompactTrigger::Overflow))
            })
            .and_then(|checkpoint| checkpoint.turn);
        let mut count = 0u32;
        let mut last: Option<&ModelCalled> = None;
        for event in self.since_compaction() {
            match &event.body {
                Body::ModelCalled(called) => last = Some(called),
                // 换过模型的，换过去以后再失败的才数（施工 8-10）。
                Body::TurnEnded(ended)
                    if ended.reason == EndReason::Error
                        && self.reference.after_change(event.seq)
                        && last.is_some_and(|called| {
                            failed_automatically(called)
                                || (passive.is_some()
                                    && event.turn == passive
                                    && resent_too_long(called))
                        }) =>
                {
                    count = count.saturating_add(1);
                }
                _ => {}
            }
        }
        count
    }
}

/// 自动的压缩：到线的、供应商报超长的。人要的不算。
fn automatic(trigger: &CompactTrigger) -> bool {
    matches!(trigger, CompactTrigger::Auto | CompactTrigger::Overflow)
}

/// 这一次是主请求，报了超长（被动压缩以后重发的那一次，施工 6-7）。
fn resent_too_long(called: &ModelCalled) -> bool {
    called.compaction.is_none()
        && called
            .error
            .as_ref()
            .is_some_and(|error| error.class == ErrorClass::ContextTooLong)
}

/// 这一次是自动压缩的摘要请求，出错了。
fn failed_automatically(called: &ModelCalled) -> bool {
    called.result == CallResult::Error && called.compaction.as_ref().is_some_and(automatic)
}

#[cfg(test)]
mod tests;
