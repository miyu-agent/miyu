//! 压缩这一步（`internal/blueprint/compaction.md` 第二、三条，施工 6-2 上）：发主请求之前，用量过了压缩线，就先发一次
//! 摘要请求；取到了摘要，写 `context.compacted`，环境、权限、会话编号几块事实比不到的注入，回到「准备好」再组装主请求。
//!
//! 摘要请求也是一次在路上的请求（[`super::call::Call`]），多记一格 [`Compacting`]：发出去、收增量、打断、重启都走
//! 同一条路，只有推给头的和说完了以后不一样。

mod compacting;
mod cut;
mod outline;
mod upto;
mod weigh;
mod written;

use super::Session;
use super::action::Action;
use super::call::Call;
use super::summary::Summarized;
use super::turn::Stage;
use crate::estimate;
use crate::event::{
    Body, CallResult, CompactTrigger, CompactionDone, CompactionProgress, ContextCompacted,
    EndReason, Event, Transient, TransientBody,
};
use crate::history::History;
use crate::id::{CommandId, Seq};
use crate::origin::By;
use crate::request::Request;
use crate::time::Timestamp;
pub(super) use compacting::Compacting;
pub(super) use cut::{cuts, settle};
pub(super) use outline::{Bar, Gist, Sheet};
pub(super) use written::Written;

/// 进度的 `expected` 夹在这两头之间：压缩前的用量折成字数，输出约是输入的四分之一、一个 token 约四个字符，两下
/// 相抵就是用量本身（openclaude 的做法）。
const EXPECTED: (u64, u64) = (20_000, 80_000);

/// 限额里的模型写成它，是说不准每次发给谁（轮换的池，`miyu-session` 的 `route.rs`）。
const UNSETTLED: &str = "none";

/// 进度的 `expected`：压之前的用量夹在 [`EXPECTED`] 两头之间。当场压的、等提前压的那一次（施工 6-11 下）一样算。
pub(super) fn expected(used: u64) -> u64 {
    used.clamp(EXPECTED.0, EXPECTED.1)
}

/// 摘要连着几次没写成、换了清单接着干的（施工 CT-6）。换清单也写一个检查点，照检查点后面的日志数不出来，所以单记；只在内存里，重启从头
/// 数。写成一次、换过模型的从头数。
/// 两种分开数：后台提前压的写不成，当场写的照样试（[`Session::stuck_behind`]）。
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Unwritten {
    /// 当场写的。
    pub(super) ahead: u32,
    /// 后台提前压的。
    pub(super) behind: u32,
    /// 最近一次写在第几条附近：在最近一次换模型前面的不算。
    pub(super) last: Option<Seq>,
}

/// 要压：替代到哪、压之前的用量、压完很快又到线连着的第几次（施工 6-6 上，`breaker.rs`）、为什么压（施工 6-7：被动压缩
/// 是 `overflow`；施工 6-8：手动压缩是 `manual`，`manual.rs`）、人附的要求（施工 6-8）。
#[derive(Debug)]
pub(super) struct Due {
    pub(super) upto: Seq,
    pub(super) used: u64,
    pub(super) refills: Option<u32>,
    pub(super) trigger: CompactTrigger,
    pub(super) instructions: Option<String>,
}

impl Session {
    /// 压缩线（`compaction.md` 第二条第 2 条，[`super::Compaction::line`]）。策略里没有压缩、没交限额、没有窗口的，没有。
    pub(super) fn line(&self) -> Option<u64> {
        let limits = self.limits.as_ref()?;
        self.policy
            .compaction
            .as_ref()?
            .line(limits.window, limits.max_output)
    }

    /// 手动、被动压缩的尾巴预算（`compaction.md` 第七条第 2 条、第六条第 3 条）：策略的 `tail`，有压缩线的不超过它的四分之一；
    /// 报了窗口、可窗口小到减去输出预留就没有线的，不超过窗口的四分之一（VP-3：不然退回策略的上限，比窗口还大，放不下的
    /// 话一句也压不掉）。策略里没有压缩的，没有。
    pub(super) fn tail_budget(&self) -> Option<u64> {
        let tail = self.policy.compaction.as_ref()?.tail;
        let window = self.limits.as_ref().and_then(|limits| limits.window);
        Some(
            self.line()
                .or(window)
                .map_or(tail, |bound| tail.min(bound / 4)),
        )
    }

    /// 压缩线以上、「窗口减输出预留」以下还能长多少（施工 6-11 补、再补）：到线不停的那一截。没有压缩线的没有。
    pub(super) fn headroom(&self) -> Option<u64> {
        let line = self.line()?;
        let limits = self.limits.as_ref()?;
        let reserve = estimate::reserve(
            limits.max_output,
            self.policy.compaction.as_ref()?.reserve_cap,
        );
        Some(limits.window?.saturating_sub(reserve).saturating_sub(line))
    }

    /// 这份请求算出的用量（`compaction.md` 第一条）：`request` 是照这时的有效历史组装的。策略里没有压缩、没交过限额的
    /// 算不了，没有。执行器开着 `DEBUG` 时也照它重估一遍，量用多久（施工 YC-14）。只读，不出动作。
    pub fn used(&self, request: &Request) -> Option<u64> {
        self.used_in(&self.history, request)
    }

    /// 照有效历史 `history` 算这份请求的用量：锚取自它（施工 6-5：压后重建先照一份试着压过的算）。
    pub(super) fn used_in(&self, history: &History, request: &Request) -> Option<u64> {
        if let Some(whole) = self.outgrown(history, request) {
            return Some(whole);
        }
        let limits = self.limits.as_ref()?;
        let anchor = estimate::anchor(history);
        Some(estimate::usage(
            request,
            anchor.as_ref(),
            &self.price()?,
            estimate::scale(history, &limits.model),
        ))
    }

    /// 换过模型、这一个还没报过数，而这份请求照本地估算连它的窗口都放不下：交回整份的估算（施工 CT-6，2026-12-29）。
    ///
    /// 上一个模型报的可能是压缩代理折叠以后的大小，换过去不一定还折叠：以前照报的 6 万算，发出去的是一百万，中转只回一句认不出的
    /// 400，每说一句都这样，换不了模型。照这个数先压再发；压完、或者这一个报过数以后，照旧看实测。不乘倍数：少算了还放不下的
    /// 才算。
    pub(super) fn outgrown(&self, history: &History, request: &Request) -> Option<u64> {
        let limits = self.limits.as_ref()?;
        let window = limits.window?;
        // 自动压缩关着的不压，照实测算（施工 AC-1）。
        if self.prepare.auto_off || self.measured_here(history, estimate::anchor(history)?.seq) {
            return None;
        }
        let whole = estimate::whole(request, &self.price()?);
        (whole > window).then_some(whole)
    }

    /// 第 `seq` 条 `model.called` 报的用量，是不是会话现在这个模型的（施工 CT-6）。限额写明是哪个模型的，照名字比：不管日志里有没有换模型
    /// 那一条，换过去又换回来的也认得出。说不准发给谁的（轮换的池）：写在最近一次换模型前面的不算；写在后面、可和换之前同一个模型的也
    /// 不算，换的那一刻它正在路上。
    pub(super) fn measured_here(&self, history: &History, seq: Seq) -> bool {
        let called = |event: &'_ Event| match &event.body {
            Body::ModelCalled(called) if called.result == CallResult::Ok && !called.aside() => {
                Some((called.endpoint.clone(), called.model.clone()))
            }
            _ => None,
        };
        let events = history.events();
        // 现在是哪个模型说不准的（`none`，轮换的池），才看写在换模型前面还是后面；说得准的，不是它报的就不算：跟着 `models.chat` 的
        // 会话改了配置，日志里没有换模型那一条。
        let Some(by) = events
            .iter()
            .find(|event| event.seq == seq)
            .and_then(called)
        else {
            return true;
        };
        let now = self.limits.as_ref().map(|limits| &limits.model);
        if now.is_some_and(|now| {
            by.0.as_ref() == Some(&now.endpoint) && by.1.as_ref() == Some(&now.model)
        }) {
            return true;
        }
        if now.is_some_and(|now| now.model.as_str() != UNSETTLED) {
            return false;
        }
        self.reference.after_change(seq)
            && events
                .iter()
                .rev()
                .filter(|event| !self.reference.after_change(event.seq))
                .find_map(called)
                .is_none_or(|before| before != by)
    }

    /// 发摘要请求：有效历史到第 `upto` 条的投影加摘要指令，名字是 `upto`。不算步数；也记进「上一次请求」，压完的
    /// 第一次主请求照它比出前缀从哪变了。请求一交出去就推一条还没写字的进度（VP-2）：执行器报「发出去了」要等响应头，
    /// 慢的模型等好几秒，头这几秒认不出在压。
    pub(super) fn start_compaction(&mut self, at: Timestamp, due: Due) -> Vec<Action> {
        let Due {
            mut upto,
            used,
            refills,
            trigger,
            instructions,
        } = due;
        // 同一步里摘要请求报过超长、调过工具、出错再来的，照记下的再发（施工 6-6 中、下、补）；替代到的变了，照头一次发。
        // 只多了记账的几条（出错的那次请求自己就记一条）的不算变，照上一次的 N：不留尾巴时 N 是日志的最后一条，每出一次错就挪一条，截过
        // 几次每回都从头数，注定超长的摘要请求一直发下去。
        let again = self.turn.as_mut().and_then(|turn| turn.again.take());
        let again = again.filter(|again| self.same_stretch(again.upto, upto));
        if let Some(again) = &again {
            upto = again.upto;
        }
        let paths = self.reread_paths(upto);
        let limit = self.reread_limit();
        let first = again.is_none();
        let (cut, groups, tries, isolated) = again.map_or((None, 0, 0, false), |again| {
            (again.cut, again.groups, again.tries, again.isolated)
        });
        let mut compacting = Compacting {
            upto,
            trigger,
            instructions,
            refills,
            before: used,
            expected: expected(used),
            written: Written::default(),
            paths: paths.clone(),
            reread: None,
            cut,
            groups,
            tries,
            isolated,
        };
        if let Some((cut, groups)) = first.then(|| self.cut_ahead(&compacting)).flatten() {
            compacting.cut = Some(cut);
            compacting.groups = groups;
        }
        let request = self.summary_request(
            upto,
            compacting.cut,
            isolated,
            compacting.instructions.as_deref(),
        );
        let fingerprint = request.fingerprint();
        let difference = self
            .last_request
            .as_ref()
            .and_then(|before| fingerprint.first_difference(before));
        self.last_request = Some(fingerprint);
        let Some(turn) = self.turn.as_mut() else {
            return Vec::new();
        };
        let started =
            Session::progress(at, Some(turn.id), turn.cause.clone(), compacting.started());
        let call = Call::new(upto, &request, difference).compacting(compacting);
        turn.stage = Stage::Asking(Box::new(call));
        // 重读排在摘要请求前面（施工 6-5）：执行器读完再发，摘要回来时结果已经记在这次请求上了。
        let mut actions = Vec::new();
        if !paths.is_empty() {
            actions.push(Action::Reread {
                seen: upto,
                paths,
                limit,
            });
        }
        actions.push(Action::CallModel {
            seen: upto,
            request,
            changed: difference,
        });
        actions.push(Action::PushTransient(started));
        actions
    }

    /// 推给头的进度：哪一回合、内核引起的。
    pub(super) fn progress(
        at: Timestamp,
        turn: Option<crate::id::TurnId>,
        cause: Option<CommandId>,
        progress: CompactionProgress,
    ) -> Transient {
        Transient {
            at,
            turn,
            by: By::Kernel,
            cause,
            body: TransientBody::CompactionProgress(progress),
        }
    }

    /// 取到了摘要：挑好代码写的几段、重读的文件（施工 6-5，[`Session::rebuild`]），写 `context.compacted`，重读的原文
    /// 交给有效历史；环境、权限、会话编号几块事实和压缩以后的有效历史比，比不到的注入；回到「准备好」，
    /// 这一批落了盘再组装主请求。返回追加的事件，和推给头的 `compaction.done`：压前、压后的用量，摘要请求的用量、
    /// 用时（施工 6-3 下）。压后照这时的有效历史组装一次算，和这一步接着要发的主请求一样。
    /// 手动压缩的（施工 6-8）：不查事实（`refresh_facts` 不查那一轮），这一轮同一批结束，排着的接着开下一轮。
    pub(super) fn compacted(
        &mut self,
        at: Timestamp,
        summarized: Summarized,
        cause: Option<CommandId>,
    ) -> (Vec<Event>, Option<Transient>) {
        let Summarized {
            upto,
            trigger,
            instructions,
            refills,
            cut,
            gist,
            before,
            usage,
            duration_ms,
            paths,
            reread,
            prepared,
            truncated,
        } = summarized;
        if matches!(gist, Gist::Summary(_)) {
            self.written(prepared);
        }
        let (summary, outline) = self.settle_gist(gist, upto, before, instructions.is_some());
        let rebuilt = self.rebuild(
            upto,
            cut,
            (&summary, outline.is_some()),
            &paths,
            reread.as_deref(),
        );
        let body = Body::ContextCompacted(Box::new(ContextCompacted {
            upto,
            summary,
            trigger: Some(trigger.clone()),
            instructions,
            notes: rebuilt.notes,
            restored: rebuilt.restored,
            refills,
            prepared,
            truncated,
            outline,
        }));
        let mut events = vec![self.record(at, By::Kernel, cause.clone(), body)];
        self.history.recall(rebuilt.texts);
        let turn = self.turn.as_mut().map(|turn| {
            turn.stage = Stage::Ready;
            turn.refresh = true;
            turn.compacted = true;
            turn.id
        });
        events.extend(self.refresh_facts(at));
        events.extend(self.refill_channel(at));
        let request = self.policy.assembler.assemble(&self.history);
        let done = self.used(&request).map(|after| Transient {
            at,
            turn,
            by: By::Kernel,
            cause: cause.clone(),
            body: TransientBody::CompactionDone(CompactionDone {
                seen: upto,
                trigger,
                before,
                after,
                usage,
                duration_ms,
                prepared,
                truncated,
            }),
        });
        if self.turn.as_ref().is_some_and(|turn| turn.manual.is_some()) {
            events.extend(self.finish_turn(at, By::Kernel, cause, EndReason::Completed));
        }
        (events, done)
    }
}

impl Compacting {
    /// 替代到哪一条。
    pub(super) fn upto(&self) -> Seq {
        self.upto
    }
}
