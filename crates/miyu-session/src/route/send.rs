//! 会话入口发一次（`internal/designs/05-内核接口.md` 第七节「驱动的规格」「HTTP 执行器」，施工 3-7 下；施工 8-6 从 `http.rs`
//! 挪来；施工 8-20 起取 blob、编码、发都调底子 `route/exchange.rs`）：一次请求在派出去的任务里走完，不占 actor，回报交回
//! actor。任务带着会话的 span，HTTP 的日志写在会话编号后面。说完了先交给路由记（施工 8-9，[`Tried`]：冷却、换端点照底子
//! 的 `route/ended.rs`，会话自己的几样在这里），出错换了端点的照「换了端点」报。
//!
//! 会话自己记的（`internal/blueprint/models.md`「怎么走」第四条第 3、5、6 条）：
//! - 成了：钉住的池，钉着的成员换成它（限额跟着换成它的）；主请求的「说到一半断了」放开。
//! - 出错：收到过增量才出错的，主请求记下它，下一次主请求还发给它；别的放开。
//! - 被叫停：什么都不记，主请求的「说到一半断了」放开。

use std::borrow::Cow;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tracing::Instrument;

use miyu_http::Progress;
use miyu_kernel::event::ErrorClass;
use miyu_kernel::id::DriverFamily;
use miyu_kernel::request::Request;
use miyu_store::blob::Blobs;

use super::base::{Ready, Speaker};
use super::ended::{Picked, Switch};
use super::exchange::{Exchanged, exchange};
use super::kept::Kept;
use super::{Pinned, lock};
use crate::config::TurnConfig;
use crate::port::{Cancel, Reports};

/// 挑定了的这一次：底子备好的、编码要的 blob 在哪、说完了会话记什么。
pub(super) struct Chosen {
    /// 这个会话的 Responses 标识（施工 RCA-2，`route/affinity.rs`）：真发给内置 Responses 驱动时才用上。
    pub(super) thread: Arc<str>,
    pub(super) ready: Ready,
    pub(super) blobs: Blobs,
    /// 会话留着的编好的历史（施工 V-42，没有主请求满 3 分钟放掉，施工 LW-3）：主请求有，旁路请求没有。
    pub(super) memo: Option<Arc<Kept>>,
    /// 说完了路由照它记（施工 8-9）。
    pub(super) tried: Tried,
}

/// 发出去的这一次，会话这一头：底子挑中的那一次，和会话钉着的那一份。
pub(super) struct Tried {
    /// 底子挑中的：冷却照它记。
    pub(super) picked: Picked,
    /// 会话钉着的那一份。
    pub(super) pinned: Arc<Mutex<Pinned>>,
    /// 这一轮的配置：换成员时照它算限额。
    pub(super) config: TurnConfig,
    /// 是主请求（摘要请求也算）：只有它认「说到一半断了」。
    pub(super) main: bool,
    /// 引用是钉住的池：成了就钉到这个成员。
    pub(super) pins: bool,
}

impl Tried {
    /// 成了。
    fn succeeded(self) {
        self.picked.succeeded();
        let picked = &self.picked.choice;
        let (changed, effort) = {
            let pinned = lock(&self.pinned);
            let changed = self.pins && picked.member.is_some() && pinned.member != picked.member;
            (changed, pinned.effort.clone())
        };
        // 限额照模型资料算，不拿着钉着的锁算；那一块事实写的档位照会话记的（施工 SM-1）。
        let limits = changed.then(|| {
            let routes = &self.picked.routes;
            let mut limits = routes.limits(&self.config, &picked.target);
            routes.stamp(&self.config, &mut limits, effort.as_deref());
            limits
        });
        let mut pinned = lock(&self.pinned);
        if self.main {
            pinned.sticky = None;
        }
        if let Some(limits) = limits {
            pinned.member.clone_from(&picked.member);
            pinned.limits = limits;
        }
    }

    /// 出错了，分类 `class`，供应商说了要等 `said_ms` 毫秒（没说的没有）；`cut`：收到过增量才出错的。
    fn failed(self, class: &ErrorClass, said_ms: Option<u64>, cut: bool) -> Switch {
        let switch = self.picked.failed(class, said_ms, cut);
        if self.main {
            lock(&self.pinned).sticky = cut.then(|| self.picked.choice.who.clone());
        }
        switch
    }

    /// 被叫停了：什么都不记，主请求的「说到一半断了」放开。
    fn cancelled(self) {
        if self.main {
            lock(&self.pinned).sticky = None;
        }
    }
}

/// 在派出去的任务里发，带着当前的 span。
pub(super) fn spawn(chosen: Chosen, request: Request, reports: Reports, cancel: Cancel) {
    // 装箱再交给 tokio（施工 LW-21）：没装箱的 future 在交进任务的路上要在栈上拷好几份。
    tokio::spawn(
        Box::pin(ask(chosen, request, reports, cancel)).instrument(tracing::Span::current()),
    );
}

/// 叫停：等到被叫停的那一个，钉住了好在几次尝试之间借用（施工 Q-2：旁路请求在池里换人）。
pub(super) type Stop = Pin<Box<dyn Future<Output = ()> + Send>>;

/// 试一次以后：回报都交了（说完了、被叫停了、出了错交给内核），或者还没收到增量就出了会冷却的错、回报还在手里（只有
/// `retry` 的才会，旁路请求照它换下一个、退会话的模型，施工 Q-2）。
pub(super) enum Attempt {
    /// 回报都交了。
    Reported,
    /// 回报还在手里：可以换一个再发。
    Retry(Box<Reports>),
}

/// 请求一次：经底子发，把回报交回 actor。被叫停的什么都不再报。请求交给底子，编码完就放（施工 V-38）：出错了内核照历史
/// 重新组装再发，用不着留着。
async fn ask(chosen: Chosen, request: Request, reports: Reports, cancel: Cancel) {
    let mut stop: Stop = Box::pin(cancel.wait());
    attempt(chosen, Cow::Owned(request), reports, &mut stop, false).await;
}

/// 试一次：经底子发，说完了照这个模型的价格算金额（施工 8-15）。`retry`：还没收到增量就出了会冷却的错的，不报，交回
/// [`Attempt::Retry`]。`request` 交进来的编码完就放，借来的（旁路请求换人还要再发）照旧借着（施工 V-38）。
pub(super) async fn attempt(
    mut chosen: Chosen,
    request: Cow<'_, Request>,
    reports: Reports,
    stop: &mut Stop,
    retry: bool,
) -> Attempt {
    // 扩展驱动进行中要人确认的问哪个会话（施工 ACP-8）：主请求的问这个会话，辅助请求的没有、当场拒。
    if let Speaker::Extension(reached) = &mut chosen.ready.speaker {
        reached.asker = reports.asker();
    }
    super::affinity::apply(
        &chosen.thread,
        &mut chosen.ready,
        &chosen.tried.picked.choice.target.provider,
    );
    let ready = &chosen.ready;
    let mut reports = reports.billed(ready.tariff.clone());
    let mut received = false;
    let mut exchanged = exchange(
        ready,
        request,
        chosen.memo.as_ref(),
        &chosen.blobs,
        reports.lead(),
        stop,
        |progress| match progress {
            Progress::Sent { request, .. } => reports.sent(ready.model.clone(), request),
            Progress::Delta(delta) => {
                received = true;
                reports.delta(delta);
            }
        },
    )
    .await;
    if let Exchanged::Ended { wire, .. } = &mut exchanged {
        // 扩展驱动报的真发出去的字节的哈希（施工 MD-2）：随说完了交给内核，记进 `model.called`。
        reports.wired(wire.take());
    }
    let (usage, classified) = match exchanged {
        Exchanged::Missing(error) => {
            chosen.tried.failed(&error.class, None, false);
            reports.ended(None, Some(error), None, None);
            return Attempt::Reported;
        }
        Exchanged::Cancelled => {
            chosen.tried.cancelled();
            return Attempt::Reported;
        }
        Exchanged::Ended {
            usage, error: None, ..
        } => {
            chosen.tried.succeeded();
            reports.ended(usage, None, None, None);
            return Attempt::Reported;
        }
        Exchanged::Ended {
            usage,
            error: Some(classified),
            ..
        } => (usage, classified),
    };
    let class = &classified.error.class;
    // 池的成员回了 404：后台确认它是不是下架了（施工 8-23）。
    chosen
        .tried
        .picked
        .check_gone(&chosen.tried.config, classified.error.status);
    let switch = chosen
        .tried
        .failed(class, classified.error.retry_after_ms, received);
    if retry && switch.cooled && !received {
        return Attempt::Retry(Box::new(reports));
    }
    // 发回去的思考被拒（施工 AN-1，`drivers/anthropic.md`「出错分类」）：连同驱动家族交给内核，内核去掉那些思考重发一次。
    if classified.bound
        && let Speaker::Builtin(driver) = &ready.speaker
        && let Ok(family) = DriverFamily::parse(driver.family())
    {
        reports.bound(family);
    }
    match switch.failover {
        true => reports.failed_over(usage, classified.error, switch.wait_ms),
        false => reports.ended(
            usage,
            Some(classified.error),
            switch.wait_ms,
            classified.excess,
        ),
    }
    Attempt::Reported
}
