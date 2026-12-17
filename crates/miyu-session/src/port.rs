//! 请求模型的端口（`02-内核.md` 第四节「执行器怎么回动作」里「请求模型」那一行）：actor 把请求交给
//! 它，它的回报送回 actor 的收件箱。3-7（下）接上驱动和 HTTP 执行器，以后资源调度夹在中间；测试里
//! 照剧本回。

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use tokio::sync::mpsc;

use miyu_drivers::DriverTexts;
use miyu_kernel::accumulate::Delta;
use miyu_kernel::event::{CallError, Cost, EffortInUse, Forked, Purpose, Usage};
use miyu_kernel::id::{ContentHash, DriverFamily, Seq, SessionId};
use miyu_kernel::origin::Model;
use miyu_kernel::request::Request;
use miyu_kernel::session::{Limits, Replaced};
use miyu_models::price::Tariff;
use miyu_store::blob::Blobs;

use crate::config::TurnConfig;
use crate::route::OneShot;
use crate::shown::Next;
use crate::timing::{Kernel, Lead};

mod cancel;
mod sight;

pub use cancel::Cancel;
pub use sight::Sight;

/// 给一个会话造请求模型的端口（施工 3-7 下）。造会话、载入时，拿到了这个会话的策略快照再造：驱动的
/// 占位冻结在快照里，核心升级改了字，老会话照样逐字节重现当时的请求（施工 3-6 上）。
pub trait Models: Send + Sync {
    /// 等造端口要的都备好了（施工 8-7：目录在写了 `ready` 以后才读完）。造会话、载入时在造端口之前等它。默认马上好。
    fn ready(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::ready(()))
    }

    /// 造这个会话的端口。
    fn port(&self, session: ForSession) -> Arc<dyn ModelPort>;

    /// 模型调用口的一次性入口（施工 8-20，`internal/blueprint/models.md`「怎么走」第十二条）：发一次、拿整段回答，和会话的
    /// 端口共用一份底子（冷却表、池的指针）。路由交它自己；照剧本回的（测试的端口）没有。
    fn one_shot(&self) -> Option<OneShot> {
        None
    }

    /// 供应商 `provider` 的模型 `model` 照配置 `resolved` 的上下文窗口（施工 9-5 再补：会话列表的 `context` 要，会话没载入也
    /// 查得到）。不知道的没有；测试的端口没有。
    fn window(
        &self,
        _resolved: &miyu_config::merge::Resolved,
        _provider: &str,
        _model: &str,
    ) -> Option<u64> {
        None
    }
}

/// 造端口时交进来的，这个会话自己的。
#[derive(Debug, Clone)]
pub struct ForSession {
    /// 会话编号。
    pub id: SessionId,
    /// 路由挑 key、换另配的头（opencode 的会话头）照哪个会话的编号（施工 8-6，`models.md` 第一条第 6 条）：一般是自己；分叉
    /// 出来的照来源会话（施工 FC-1）：前缀和来源会话一样，上游认同一个会话头才吃得到它的缓存。Responses 的会话标识也照它算
    /// （施工 RCA-2）。
    pub seed: SessionId,
    /// 造会话、载入时取的那一份配置（施工 8-6）：会话用哪个模型、限额照它定。
    pub config: TurnConfig,
    /// 驱动的占位：取自这个会话的策略快照。
    pub texts: DriverTexts,
    /// blob：编码要用的图、文件在这里。
    pub blobs: Blobs,
    /// 会话记着的引用（施工 8-8）：模型或 `@池`。造会话的是 `session.created` 的 `model`；载入的是内核从日志算的
    /// （`Session::reference()`，施工 8-10：被后来带 `model` 的 `session.policy_changed` 盖掉）。以前的日志没有这一格的、
    /// 造的时候连 `models.chat` 都没配的是空的：照造端口这一刻的 `models.chat`。
    pub reference: Option<String>,
    /// 最近一条发出去了的 `model.called` 发给了谁（施工 8-8，「起草时定的」第 2 条）：引用是钉住的池的，照它认钉着的成员。
    /// 新造的会话、一次都没发出去过的没有。
    pub sent: Option<Model>,
    /// 会话记的思考强度（施工 SM-1，设计 51）：造会话的没有；载入的是内核从日志算的（`Session::effort()`）。
    pub effort: Option<String>,
    /// 会话的上下文上限（施工 CTX-1，设计 68）：造会话、分叉的没有；载入的是内核从日志算的（`Session::context()`）。
    pub context: Option<u64>,
    /// 会话钉的看图模型（施工 VM-1）：造会话、分叉的没有（`session.create` 带的造好以后才记，第一轮开始交）；载入的是内核
    /// 从日志算的（`Session::vision()`）。
    pub vision: Option<String>,
}

impl ForSession {
    /// 载入的会话 `id` 挑 key、换会话头照哪个会话的编号（[`ForSession::seed`]，施工 FC-1）：`session.created` 记了 `forked`
    /// 的照来源会话（来源会话不会是分叉出来的，照它的编号就是照它用的那一个），别的照自己。
    pub fn seed_of(id: &SessionId, forked: Option<&Forked>) -> SessionId {
        forked.map_or(id, |forked| &forked.from).clone()
    }
}

/// 辅助请求的总时限（施工 TT-3，2026-11-13 项目主人定）：起标题、回顾从交给端口起最多等 180 秒，到时没说完当失败；提前压
/// 的摘要不管（`actor/model/overdue.rs` 的名单）。主请求不受它管：施工 TO-2 起不照安静多久判错，也没有总时限。是常量，不进配置。
pub const ASIDE_LIMIT: std::time::Duration = std::time::Duration::from_secs(180);

/// 请求模型的端口。
pub trait ModelPort: Send + Sync {
    /// 发给哪个端点的哪个模型：记进运行日志的 `request` 那一行。路由的是这个会话钉着的、上一次解析出来的那一个（施工 8-6：
    /// 回合开始时照新的配置可能换，真发给谁记在 `model.called` 里）。
    fn model(&self) -> Model;

    /// 会话这时生效的引用（施工 8-8）：模型或 `@池`。派子代理不写池时，子会话记下它（`models.md` 第三条第 4 条）。路由的是
    /// 钉着的那一个；不知道的（测试的端口）没有。
    fn reference(&self) -> Option<String> {
        None
    }

    /// 回合开始（施工 8-10，`models.md`「怎么走」第六条第 3 条）：照这一轮的配置 `config` 重新解析会话的引用 `reference`
    /// （内核交的，以前的会话没有的照端口自己记着的）；端点、限额跟着换。钉着的没了、退回了这一轮的 `models.chat` 的，
    /// 交回原来的和退回的，内核记下。会话记的思考强度换成内核交的 `effort`（施工 SM-1），钉的看图模型换成 `vision`（施工
    /// VM-1：这一轮的转述照它发）。不重新解析的（测试的端口）什么都不做。
    fn turn(
        &self,
        _config: &TurnConfig,
        _reference: Option<&str>,
        _effort: Option<&str>,
        _vision: Option<&str>,
    ) -> Option<Replaced> {
        None
    }

    /// 会话的上下文上限换了（施工 CTX-1，设计 68 第四节）：以后交的限额的窗口取模型的和它里小的（[`Limits::capped`]），下一次
    /// 请求起生效，不等下一轮。会话 actor 照内核从日志算的交，交完照 [`ModelPort::limits`] 再交给内核。不管上限的（测试的端口）
    /// 什么都不做。
    fn cap(&self, _context: Option<u64>) {}

    /// 换了还没开回合的（施工 MC-1，`route/upcoming.rs`）：照这一刻的配置 `config` 预演下一个回合开始会怎么解析内核记着的引用
    /// `reference`、思考强度 `effort`，给头看；不改钉着的。和钉着的一样的、不预演的（测试的端口）没有。
    fn upcoming(
        &self,
        _config: &TurnConfig,
        _reference: Option<&str>,
        _effort: Option<&str>,
    ) -> Option<Next> {
        None
    }

    /// 接下来那个模型真用的思考强度（施工 8-18，`models.md`「怎么走」第十一条第 7 条）：给头看的，`subscribe`、
    /// `model.changed` 照它写，会话记的压着配置的（施工 SM-1）。轮换的池、什么都不带的、不知道的（测试的端口）没有。
    fn effort(&self) -> Option<EffortInUse> {
        None
    }

    /// 这个模型的限额：窗口、最大输出、一张图怎么算（施工 6-3 上）。会话 actor 造会话、载入以后交给内核。不知道的
    /// 都是没有：不主动压。
    fn limits(&self) -> Limits {
        Limits {
            model: self.model(),
            window: None,
            max_output: None,
            images: None,
            blind: false,
            identity: None,
        }
    }

    /// 辅助请求（起标题、回顾）最多等多久（施工 TT-3）：从交给端口起算，到时没说完 actor 叫停它、照出错交给
    /// 内核。出厂的端口都是 [`ASIDE_LIMIT`]；只有测试的端口设短的，不用真等。
    fn aside_limit(&self) -> std::time::Duration {
        ASIDE_LIMIT
    }

    /// 一轮结束了（施工 QU-1）：路由在后台查一次这一家的额度，不挡回合。测试的端口不管。
    fn turn_ended(&self) {}

    /// 换快照了（施工 P-1 三补）：驱动的占位换成新快照的 `texts`，以后的请求照它写。测试的端口不管。
    fn retext(&self, _texts: DriverTexts) {}

    /// 供应商自己的联网工具这一刻给不给得了（设计 72，施工 DSR-3）：会话钉着的引用指到的模型（池是每一个成员）都是档案写了
    /// `search` 的那一家、走档案写的驱动、地址是官方的、思考没关，才交档案里的那一份；别的、不知道的（测试的端口）没有。
    /// 回合开始解析过引用以后问，actor 照它和快照里钉的判断要不要换工具面（`actor/persona/search.rs`）。
    fn search_offer(&self) -> Option<miyu_policy::SearchOffer> {
        None
    }

    /// 换快照了、载入了（设计 72）：要声明的供应商侧工具换成 `hosted`，发给满足条件的端点时接在 `tools` 末尾。
    fn declare(&self, _hosted: Vec<String>) {}

    /// 替看不了图的模型看图（施工 8-17，`internal/blueprint/models.md`「怎么走」第十三条第 4 条）：照这一轮的配置 `config` 把
    /// `request` 经一次性入口发给会话钉的看图模型（施工 VM-1，回合开始交的），没钉的发给 `models.vision`，说完了交给 `sight`。马上返回，在别的任务里发，带上当前的 span。没有一次性
    /// 入口的（测试的端口）当场交没成。
    fn describe(&self, request: Request, config: &TurnConfig, sight: Sight) {
        let _ = (request, config);
        sight.unseen("this model port cannot describe images".to_string());
    }

    /// 发一次请求。马上返回，在别的任务里发：actor 不等它。`config` 是这一轮的配置（回合开始时冻结的，施工 8-4）：这一轮
    /// 的每一次请求都照它，中途改了配置下一轮才用上。
    ///
    /// 回报照先后交给 `reports`：先报发出去了，再一段段交增量，最后报说完了；没发出去就失败了的，
    /// 直接报说完了。`cancel` 叫停了就停下，什么都不再报：会话不要这次请求了，或者会话停了。在别的
    /// 任务里发的，带上当前的 span（`tracing::Span::current()`），发出来的日志才带着会话编号。
    fn call(
        &self,
        seen: Seq,
        request: Request,
        config: &TurnConfig,
        reports: Reports,
        cancel: Cancel,
    );
}

/// 一次请求的回报送回哪里。
#[derive(Debug)]
pub struct Reports {
    seen: Seq,
    /// 辅助请求的用途（施工 3-8 四补的回顾、五补的起标题）：回报另走一路，不和主请求的 `seen` 撞。主请求没有。
    purpose: Option<Purpose>,
    /// 这一次真发给的模型的价格（施工 8-15，[`Reports::billed`]）：说完了照用量算金额。没有的不算。
    tariff: Option<Tariff>,
    /// 旁路请求退到了会话的模型（施工 Q-2，[`Reports::fell_back`]）：随发出去了报给内核。
    fell_back: bool,
    /// 真发出去的字节的哈希（施工 MD-2，[`Reports::wired`]）：扩展驱动在结尾报的，随说完了交给内核。
    wire: Option<ContentHash>,
    /// 发回去的思考被这一家驱动的供应商拒了（施工 AN-1，[`Reports::bound`]）：随说完了交给内核。
    bound: Option<DriverFamily>,
    /// 分段量用时带着走的那一半（施工 YC-14，`timing.rs`）：`DEBUG` 关着的是空的。
    lead: Lead,
    back: mpsc::UnboundedSender<Back>,
}

impl Reports {
    pub(crate) fn new(seen: Seq, back: mpsc::UnboundedSender<Back>) -> Reports {
        Reports {
            seen,
            purpose: None,
            tariff: None,
            fell_back: false,
            wire: None,
            bound: None,
            lead: Lead::start(seen),
            back,
        }
    }

    /// 辅助请求的回报（施工 3-8 四补、五补）：名字是用途和它照到的那一条 `upto`。
    pub(crate) fn aside(purpose: Purpose, upto: Seq, back: mpsc::UnboundedSender<Back>) -> Reports {
        Reports {
            seen: upto,
            purpose: Some(purpose),
            tariff: None,
            fell_back: false,
            wire: None,
            bound: None,
            lead: Lead::start(upto),
            back,
        }
    }

    /// 带上内核那一头量的用时（施工 YC-14）：主请求交给端口之前交。
    #[must_use]
    pub(crate) fn timed(mut self, kernel: Option<Kernel>) -> Reports {
        self.lead = self.lead.with(kernel);
        self
    }

    /// 分段量用时带着走的那一半（施工 YC-14）：发的任务照它接着量。
    pub(crate) fn lead(&self) -> Lead {
        self.lead
    }

    /// 这一次照 `tariff` 算金额（施工 8-15，`internal/blueprint/models.md`「怎么走」第九条第 3 条）：端口挑定了真发给的模型以后
    /// 交，说完了照报的用量算好，随说完了交给内核。不交的（测试的剧本）不算，`model.called` 不写 `cost`。
    #[must_use]
    pub fn billed(mut self, tariff: Option<Tariff>) -> Reports {
        self.tariff = tariff;
        self
    }

    /// 这一次是旁路请求退到了会话的模型（施工 Q-2，设计 43 第三节第 3 条）：登记的档位池全在冷却、都出错了。端口挑定了
    /// 以后交，`model.called` 写 `fell_back`。
    #[must_use]
    pub fn fell_back(mut self) -> Reports {
        self.fell_back = true;
        self
    }

    /// 真发出去的字节的哈希是 `wire`（施工 MD-2，设计 66 第七节第 3 条）：扩展驱动说完了报的，随说完了交给内核，记进
    /// `model.called` 的 `sent`。内置驱动不交。
    pub(crate) fn wired(&mut self, wire: Option<ContentHash>) {
        self.wire = wire;
    }

    /// 发回去的思考被驱动家族 `family` 的供应商当成绑在别的对话上拒了（施工 AN-1，`drivers/anthropic.md`「出错分类」）：说完了
    /// 交给内核，内核去掉那些思考重发一次。
    pub(crate) fn bound(&mut self, family: DriverFamily) {
        self.bound = Some(family);
    }

    /// 扩展驱动进行中要人确认时问哪个会话（施工 ACP-8）：主请求问这个会话，辅助请求没有。
    pub(crate) fn asker(&self) -> Option<crate::route::Asker> {
        let back = self.back.clone();
        self.purpose.is_none().then_some(crate::route::Asker {
            seen: self.seen,
            back,
        })
    }

    /// 是哪一种辅助请求；主请求没有（施工 3-8 五补）。端口照请求发，用不着它；测试的端口照它分剧本。
    pub fn purpose(&self) -> Option<&Purpose> {
        self.purpose.as_ref()
    }

    /// 发出去了：发给了哪个模型，请求字节的哈希。
    pub fn sent(&self, model: Model, request: ContentHash) {
        self.send(Report::Sent {
            model,
            request,
            fell_back: self.fell_back,
        });
    }

    /// 一段增量。
    pub fn delta(&self, delta: Delta) {
        self.send(Report::Delta(delta));
    }

    /// 说完了：正常说完的带用量，出错的带分类和原话，供应商说了要等多久的带上毫秒数，超长的带上超了多少 token
    /// （施工 6-6 中）。
    pub fn ended(
        self,
        usage: Option<Usage>,
        error: Option<CallError>,
        wait_ms: Option<u64>,
        excess: Option<u64>,
    ) {
        let cost = self.cost(usage.as_ref());
        self.send(Report::Ended {
            usage,
            cost,
            error,
            wait_ms,
            excess,
            failover: false,
            sent: self.wire.clone(),
            bound: self.bound.clone(),
        });
    }

    /// 出错了，端口换了端点（施工 8-9，`models.md`「怎么走」第五条第 3 条）：内核不管分类当场再来。`wait_ms` 是别的候选都在
    /// 冷却时要等多久，有别的能用的没有。
    pub fn failed_over(self, usage: Option<Usage>, error: CallError, wait_ms: Option<u64>) {
        let cost = self.cost(usage.as_ref());
        self.send(Report::Ended {
            usage,
            cost,
            error: Some(error),
            wait_ms,
            excess: None,
            failover: true,
            sent: self.wire.clone(),
            bound: None,
        });
    }

    /// 照交来的价格和报的用量算金额：没有价格、没报用量、算不出的没有。
    fn cost(&self, usage: Option<&Usage>) -> Option<Box<Cost>> {
        self.tariff.as_ref()?.cost(usage?).map(Box::new)
    }

    #[expect(
        clippy::let_underscore_must_use,
        reason = "会话停了就送不进去：回报没人要了，丢掉"
    )]
    fn send(&self, report: Report) {
        let back = match &self.purpose {
            Some(purpose) => Back::Aside {
                purpose: purpose.clone(),
                upto: self.seen,
                report,
            },
            None => Back::Report {
                seen: self.seen,
                report,
            },
        };
        let _ = self.back.send(back);
    }
}

/// 请求的一样回报。
#[derive(Debug)]
pub(crate) enum Report {
    /// 发出去了。
    Sent {
        model: Model,
        request: ContentHash,
        /// 旁路请求退到了会话的模型（施工 Q-2）。
        fell_back: bool,
    },
    /// 一段增量。
    Delta(Delta),
    /// 说完了。`failover`：出错以后端口换了端点（施工 8-9）。
    Ended {
        usage: Option<Usage>,
        /// 装在盒子里：照 `model.called` 的那一格，回报不平白变大。
        cost: Option<Box<Cost>>,
        error: Option<CallError>,
        wait_ms: Option<u64>,
        excess: Option<u64>,
        failover: bool,
        /// 真发出去的字节的哈希（施工 MD-2）：扩展驱动报的。
        sent: Option<ContentHash>,
        /// 发回去的思考被这一家驱动的供应商拒了（施工 AN-1）。
        bound: Option<DriverFamily>,
    },
}

/// 执行器送回 actor 的：请求的回报、到点了、工具的回报。
#[derive(Debug)]
pub(crate) enum Back {
    /// 请求 `seen` 的一样回报。
    Report { seen: Seq, report: Report },
    /// 辅助请求（用途 `purpose`、照到 `upto`）的一样回报（施工 3-8 四补、五补）。
    Aside {
        purpose: Purpose,
        upto: Seq,
        report: Report,
    },
    /// 辅助请求（用途 `purpose`、照到 `upto`、`asked` 那一刻交给端口的）到了总时限（施工 TT-3，`actor/overdue.rs`）。
    AsideOverdue {
        purpose: Purpose,
        upto: Seq,
        asked: std::time::Instant,
    },
    /// 为请求 `seen` 等的时刻到了。
    Woke { seen: Seq },
    /// 第 `call_id` 次调用（脚本里调的带序号 `nested`）等确认等到了截止的时刻（施工 CD-1，`actor/expiry.rs`）。
    ApprovalExpired {
        call_id: miyu_kernel::id::CallId,
        nested: Option<u32>,
    },
    /// 跑工具的任务送回来的（施工 4-2）。
    Tool(crate::tools::ToolBack),
    /// 扩展的守卫答了（施工 HK-1，`actor/guarding.rs`）：哪一次调用，合上策略以后的结论。
    Guarded {
        waiting: crate::actor::Waiting,
        verdict: miyu_kernel::session::Verdict,
    },
    /// 脚本里调工具的端口、跑它的任务送回来的（施工 M-2，`tools/nested.rs`）。
    Nested(crate::tools::NestedBack),
    /// 一条后台命令结束了（施工 7-3）。
    Job(crate::jobs::Ended),
    /// 监视的命令攒好了一批行（施工 MN-1 上）。
    JobLines(crate::jobs::Lines),
    /// 人用 `!` 打的一条命令跑完了（施工 SH-1 上，`tools/person.rs`）。
    Shell(miyu_kernel::event::ShellRan),
    /// 替它看图回来了（施工 8-17）：哪一张图，成了的替它看的模型和转述，没成的为什么。
    Described {
        blob: ContentHash,
        seen: Result<(Model, String), String>,
    },
    /// 抽取的第 `generation` 个闹钟响了（施工 R-6 上，`actor/extract.rs`）；`forced` 的是不等闲的那一次（施工 E-5），不看第几个。
    ExtractDue { generation: u64, forced: bool },
    /// 抽取读回来的（施工 R-6 上）：第几个闹钟、是不是不等闲的那一次；上次抽到哪、日志里的事件，读不成的是为什么。
    ExtractRead {
        generation: u64,
        forced: bool,
        read: Result<crate::memory::Read, String>,
    },
    /// 派出去抽的一次走完了（施工 V-51，`actor/extract.rs`）：抽取的账在那个任务里放下，只为叫醒 actor 照账看一眼退不退得下。
    Extracted,
    /// 人叫她现在就整理（施工 R-7 补，`/dream`）读回来的：第几个闹钟；上次抽到哪、日志里的事件，读不成的是为什么；合完把结果
    /// 交回的那一头。
    DreamRead {
        generation: u64,
        read: Result<crate::memory::Read, String>,
        reply:
            tokio::sync::oneshot::Sender<Result<crate::memory::Dreamed, crate::memory::NotDreamed>>,
        /// 人叫停了就停（施工 R-22）：叫的那一刻起听着。
        hush: crate::memory::Hush,
    },
    /// 扩展驱动在请求 `seen` 进行中要人确认（施工 ACP-8，`actor/driver_asks.rs`）：哪个驱动、`driver.approve` 的参数、答的那一头。
    DriverAsk {
        seen: Seq,
        driver: miyu_models::provider::DriverRef,
        params: serde_json::Value,
        reply: crate::route::Answerer,
    },
    /// 等会话 `session` 等不到了（施工 C-6，`peers.rs`）：到点了是 `expired`，订的时候它不在了是 `gone`。
    WatchEnded {
        session: miyu_kernel::id::SessionId,
        reason: miyu_kernel::event::IdleReason,
    },
}
