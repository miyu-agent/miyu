//! 被动压缩（`internal/blueprint/compaction.md` 第六条，施工 6-7）：主请求被供应商报上下文超长，一个字都没收到的，先压一次
//! 再重发一次。本地估算偏小（例如图片算少了）时的兜底。
//!
//! 报超长那一刻定下压不压，记在回合上（[`super::turn::Turn`] 的 `passive`），回到准备好；这一批落了盘照常走发请求那一步，
//! 照那时的有效历史（环境、权限、会话编号几块事实查过了）定压什么，先发摘要请求（`trigger` 是 `overflow`），压完照常组装、重发。重发还超长、最后一组还压得动的，连它
//! 再压一次（施工 CT-6）；再超长，照一次压缩失败算（第十条第 3 条）。

use super::Session;
use super::action::Action;
use super::compaction::Due;
use super::turn::Stage;
use crate::estimate;
use crate::event::{CompactTrigger, EndReason, Event};
use crate::id::{CommandId, Seq};
use crate::origin::By;
use crate::time::Timestamp;

/// 回合上记着的被动压缩（[`super::turn::Turn`] 的 `passive`）。
#[derive(Debug)]
pub(super) enum Passive {
    /// 主请求刚报了超长：发请求那一步照那时的有效历史定压什么。
    Due,
    /// 被动压缩的摘要请求要再来（能重试的错、截短、改走隔离式）：照上一次定的再压，不看压缩线。
    Again(Due),
    /// 自动压缩的摘要没写成，不再来了：光换清单，不看清单有多长（施工 CT-6）。
    Outline(Due),
}

impl Session {
    /// 主请求报了超长（`context_too_long`）。`replied` 是收到过输出、写成了半截回复。交回 `None` 是要先压再重发（记在
    /// 回合上，回到准备好，落了盘在发请求那一步定压什么，[`Session::passive_compaction`]）；交回 `Some` 是照出错结束，
    /// 里面是要排在 `turn.ended` 前面的事件（暂停）。
    ///
    /// 照出错结束的：这一步被动压过、重发还超长、再没有能压的（算一次失败，数到了写暂停）；收到过输出的（免得半截回答、重复执行）；
    /// 自动压缩关着的（施工 AC-1：不自动压、不重试）；快照里没有压缩的。
    pub(super) fn overflow(
        &mut self,
        at: Timestamp,
        cause: Option<CommandId>,
        replied: bool,
    ) -> Option<Vec<Event>> {
        let turn = self.turn.as_ref()?;
        let squeeze = turn.overflowed && !turn.squeezed && !replied && self.whole_upto().is_some();
        if turn.overflowed && !squeeze {
            return Some(self.after_failure(at, cause, None).into_iter().collect());
        }
        if replied || self.prepare.auto_off || self.policy.compaction.is_none() {
            return Some(Vec::new());
        }
        let turn = self.turn.as_mut()?;
        turn.passive = Some(Passive::Due);
        turn.overflowed = true;
        turn.squeezed = squeeze;
        // 压完重发的还是这一步（第六条第 1 条）：不算进请求数，不然报超长的是最后一步时，重发就把步数用超了。
        turn.retrying = true;
        turn.stage = Stage::Ready;
        None
    }

    /// 发请求那一步，主请求报过超长：定压什么再压（第六条第 3 条）。没有能压的，这一轮照出错结束。
    pub(super) fn passive_compaction(&mut self, at: Timestamp) -> Vec<Action> {
        let cause = self.turn.as_ref().and_then(|turn| turn.cause.clone());
        let Some(due) = self.overflow_due() else {
            let events = self.finish_turn(at, By::Kernel, cause, EndReason::Error);
            return vec![Action::Append(events)];
        };
        // 光换清单就够的先换（施工 CT-5），马上重发，不用再请求一次。
        match self.outline_enough(&due, self.bar(&due)) {
            Some((upto, sheet)) => self.outline_now(at, Due { upto, ..due }, sheet),
            None => self.start_compaction(at, due),
        }
    }

    /// 连最后一组也压的切点（施工 CT-6）：这一轮要回应的话照样不压。
    fn whole_upto(&self) -> Option<Seq> {
        self.compaction_upto(self.tail_budget()?, &self.price()?, false)
    }

    /// 被动压缩压什么（第六条第 3 条）：尾巴照第三条第 2 条留、至少留最后一组；前面不到总共一成的、压过前面重发还放不下的，连最后一组
    /// 一起压（施工 CT-6：本地估得偏小，她没看过的那份先发了一次，放不下的是它）；没有能压的，没有。压之前的用量
    /// 照这时的有效历史组装一次算，至少是窗口、整份估算那么大。
    fn overflow_due(&self) -> Option<Due> {
        let price = self.price()?;
        let budget = self.tail_budget()?;
        let window = self.limits.as_ref().and_then(|limits| limits.window);
        let squeezed = self.turn.as_ref()?.squeezed;
        let last = self.last_kept(budget, &price).filter(|_| !squeezed);
        let upto = last
            .filter(|last| last.before >= last.kept / 9)
            .map(|last| last.upto)
            .or_else(|| self.whole_upto())
            .or(last.map(|last| last.upto))?;
        let request = self.policy.assembler.assemble(&self.history);
        // 供应商说放不下，报过的数就信不过了（压缩代理折叠以后的小数，施工 CT-6）：至少有一个窗口、整份估算那么大。照小的算，换清单
        // 看着省不下，摘要又发不出去，明明压得动却出错结束。
        let used = self
            .used(&request)
            .unwrap_or(0)
            .max(estimate::whole(&request, &price))
            .max(window.unwrap_or(0));
        Some(Due {
            upto,
            used,
            refills: self.refills(),
            trigger: CompactTrigger::Overflow,
            instructions: None,
        })
    }
}

#[cfg(test)]
mod tests;
