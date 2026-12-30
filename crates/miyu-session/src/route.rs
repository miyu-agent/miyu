//! 每个会话的路由（`internal/blueprint/models.md`「怎么走」第一条、第三条、第四条、第五条，`session/actor.md` 第 8 条，施工
//! 8-6 起）：请求模型的端口的真实现，取代原来照环境变量接一个端点的 `HttpModels`。
//!
//! 施工 8-20 起它是模型调用口的会话入口（「怎么走」第十二条）：排候选、挑没在冷却的、备好、发、记冷却都调底子
//! （`route/base.rs`、`route/choice.rs`、`route/pool.rs`、`route/exchange.rs`、`route/ended.rs`），和一次性入口
//! （`route/once.rs` 的 [`OneShot`]）共用冷却表、池的指针。下面这几样只有会话入口有。
//!
//! - 造端口时（造会话、载入）记下这个会话用的引用：造的是 `session.created` 的 `model`（施工 8-8，模型或 `@池`），载入的是
//!   内核从日志算的（施工 8-10，换过的算换过以后的），都没有的照那一刻的 `models.chat`。限额（窗口、最大输出、一张图怎么
//!   算）照它定，交给内核；钉住的池钉着的成员换了，限额跟着换（施工 8-9，会话 actor 比了交给内核）。
//! - 回合开始时照这一轮的配置重新解析（施工 8-10，`route/turn.rs`）：换了模型、钉着的没了、配置改了，端点、限额都在这一刻
//!   换，钉着的没了的退回 `models.chat`、交给内核记下。
//! - 池（施工 8-8，`route/pool.rs`）：钉住的造端口时就钉上一个成员（载入的照最近一条发出去了的 `model.called` 认回来，认不
//!   出的取指针指的），以后先发给它；轮换的每次请求从指针指的成员起。
//! - 每一次请求照这一轮冻结的配置（[`crate::TurnConfig`]）重新解析：钉着的引用解析得出就用它；解析不出的退回这一轮的
//!   `models.chat`，退得回去的以后就钉在它上面；都不行的当场说完，分类 `no_model`，不发（第一条第 7 条）。
//! - 候选（施工 8-9，`route/choice.rs`）：一个候选是一家、一个 key、一个模型。会话照编号钉一个 key（`miyu_models::keys`），
//!   出错换过去、成了的那一个以后在前；取不到值的 key 不当候选。池照先后排下来每个成员的。取排在最前、没在冷却的；上一次
//!   主请求说到一半断了的还发给它；都在冷却的，只有一个候选的照发，不止一个的不发、交 `cooling`。
//! - 说完了（施工 8-9，`route/ended.rs`）：出错的照分类记冷却，还有别的候选的说「换了端点」（`failover`），内核当场再来；
//!   成了的清零，钉住的池钉到它，会话的 key 换成它。
//! - 地址：写死的直接用，是环境变量的引用的照 `config.secret` 取（施工 8-6b，`miyu_models::provider::resolve_base_url`），
//!   和取 key 同一个办法；取不到也是 `no_model`，地址不会流进请求之外的任何地方。
//! - 发：照驱动编码、经 HTTP 执行器发、流式读回来（[`send`]），和原来一样。地址落在本机的不走代理（施工 8-11 补，
//!   `http.md`「客户端」第 5 条）：照地址在 `client`、`direct` 两个客户端里挑一个（[`Routes`]），核心起来时两个都造好。
//! - 资料（施工 8-7）：窗口、最大输出、能收什么照核心一份的模型资料查（[`ModelData`]，`miyu_models::facts`）；目录在写了
//!   `ready` 以后才读完，造端口之前先等它（[`Models::ready`]）。报上下文超长、说了上限、比手头的窗口小的，记下用出来的
//!   窗口（第二条第 9 条）：新造的、载入的会话用上，开着的会话下一个回合开始时用上（施工 8-10）。
//! - 第一次接入（施工 8-11）：探本机的服务（`route/local.rs`）、试一家供应商（`route/probe.rs`），协议的 `provider.detect`、
//!   `provider.test` 调它们；和拉列表一样在这一层，不属于哪个会话。
//! - 思考强度（施工 8-18；会话那一层 8-18（补）去掉、SM-1 加回来，`route/effort.rs`）：会话记的一档造端口、回合开始时
//!   收下；每次请求照真发的那个模型挑，它有会话那一档的照会话的，不然照配置的默认；给头看的那一档、
//!   限额里那一块事实写的档位照限额里的模型算。
//! - 看不看得了图（施工 8-17）：限额的 `blind` 照模型资料的 `inputs`，池里有一个成员看不了就算看不了；替它看图经一次性入口
//!   发给会话钉的看图模型（施工 VM-1：造端口时照内核从日志算的，回合开始换成内核交的），没钉的发给 `models.vision`
//!   （`route/sight.rs`）。
//! - 会话的上下文上限（施工 CTX-1，设计 68）：造端口时收下内核从日志算的，变了 actor 当场交；交限额时窗口取模型的和它里小的。
//! - 供应商的额度（施工 QU-1，`route/quota.rs`）：一轮结束在后台查一次上一次解析出来的那一家，档案没写查额度接口的不查。
//! - 换了还没开回合的（施工 MC-1，`route/upcoming.rs`）：照下一个回合开始会怎么解析预演一遍给头看，不改钉着的。

mod affinity;
mod base;
mod choice;
mod driver_port;
mod effort;
mod ended;
pub(crate) mod endpoint;
mod exchange;
mod extension;
mod identity;
mod kept;
pub(crate) mod lists;
mod local;
mod once;
mod placeholder;
mod pool;
mod probe;
mod quota;
mod retire;
mod scaled;
mod search;
mod send;
mod sent_headers;
pub(crate) mod shared;
mod side;
mod sight;
mod turn;
mod upcoming;

pub use driver_port::{Broken, Declared, DriverAsk, DriverPort, NotYet, Pending as DriverPending};
pub use endpoint::Missing;
/// `driver.check` 的样本和比法（施工 MD-3）。
pub use extension::check as driver_check;
pub(crate) use extension::{Answerer, Asker};
pub use lists::{REFETCH, STALE, refresh_list};
pub use local::{LOCAL_WAIT, Running, find_local};
#[cfg(any(test, feature = "testkit"))]
pub(crate) use once::Said;
pub use once::{Answer, Ask, OneShot, Unanswered, Watched};
pub use probe::{Probe, Probed, Stage, probe};
pub use quota::{REUSE as QUOTA_REUSE, quota};
pub use retire::Retirement;
pub use shared::{
    CatalogReader, CatalogWant, CatalogWanted, FIRST_CATALOG_WAIT, Holding, LISTING_CAP,
    LISTING_FILE, Listed, ModelData, ModelDirs, Observed, RECALL_CAP, RECALL_FILE, read_observed,
};

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak};
use std::time::Duration;

use miyu_drivers::{DeepSeekImages, DriverTexts};
use miyu_http::Client;
use miyu_kernel::estimate::ImagePrice;
use miyu_kernel::event::{CallError, EffortInUse, ErrorClass};
use miyu_kernel::id::{ModelName, ProviderId, Seq, SessionId};
use miyu_kernel::origin::Model;
use miyu_kernel::request::Request;
use miyu_kernel::session::{Limits, Replaced};
use miyu_models::cooldown::Candidate;
use miyu_models::facts::facts;
use miyu_models::pools::Member;
use miyu_models::profile::ImageTokens;
use miyu_models::provider::{self, NOT_CONFIGURED, NoModel, Target};
use miyu_models::reference::Resolved;
use miyu_store::blob::Blobs;

use crate::TARGET;
use crate::config::TurnConfig;
use crate::port::{Cancel, ForSession, ModelPort, Models, Reports, Sight};
use base::Seat;
use choice::Unsent;
pub(crate) use kept::KEEP;
use kept::Kept;

/// 请求模型时有限地等的那两处的基数（`miyu_http::Attempt::idle`）：说完以后只差流的结尾再等的那一截、读出错的响应体时
/// 每一片最多等多久。施工 TO-2（2026-12-07 项目主人定）起不再拿它判卡住，也不照思考强度放大：对方多久不出新的内容都
/// 接着等，连接断没断只认 TCP 保活。
pub const IDLE: Duration = Duration::from_secs(180);

/// 还没有模型、轮换的池的限额里写的端点和模型（施工 8-9 起会话 actor 也认它：限额里的模型是它的，不推 `model.changed`）。
pub(crate) const NONE: &str = "none";

/// 核心一份的：HTTP 客户端、模型资料（档案、目录、用出来的、供应商的列表、冷却表）、等的基数。给每个会话造一个路由。
#[derive(Clone)]
pub struct Routes {
    /// HTTP 客户端：一个核心一个，连接跨请求复用，照环境变量走代理。
    pub client: Client,
    /// 不走代理的那一个：地址落在本机时用（施工 8-11 补，`http.md`「客户端」第 5 条）。
    pub direct: Client,
    /// 模型资料（施工 8-7）。
    pub data: Arc<ModelData>,
    /// 等的基数，平时是 [`IDLE`]。
    pub idle: Duration,
}

impl Models for Routes {
    fn ready(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.data.wait())
    }

    fn port(&self, session: ForSession) -> Arc<dyn ModelPort> {
        let config = &session.config;
        let values = config.resolved.values();
        let reference = session.reference.or_else(|| provider::chat(&values));
        let resolved = reference
            .as_deref()
            .and_then(|text| self.resolve(&values, text).ok());
        // 池不用会话记的那一档（SM-1 补，同 `Route::begin`）。
        let effort = session
            .effort
            .filter(|_| !matches!(resolved, Some(Resolved::Pool(_))));
        let (member, mut limits) = match resolved {
            Some(Resolved::Model(target)) => (None, self.limits(config, &target)),
            Some(Resolved::Pool(pool)) => self.pool_start(config, &pool, session.sent.as_ref()),
            None => (None, nothing()),
        };
        self.stamp(config, &mut limits, effort.as_deref());
        Arc::new_cyclic(|me| Route {
            me: me.clone(),
            shared: self.clone(),
            thread: affinity::thread(&session.seed),
            seed: session.seed,
            texts: RwLock::new(session.texts),
            blobs: session.blobs,
            pinned: Arc::new(Mutex::new(Pinned {
                reference,
                member,
                last: limits.model.clone(),
                limits,
                sticky: None,
                effort,
                context: session.context,
                vision: session.vision,
                config: session.config,
            })),
            memo: Arc::new(Kept::default()),
            search: search::Held::default(),
        })
    }

    fn one_shot(&self) -> Option<OneShot> {
        Some(OneShot::new(self.clone()))
    }

    fn window(
        &self,
        resolved: &miyu_config::merge::Resolved,
        provider: &str,
        model: &str,
    ) -> Option<u64> {
        let values = resolved.values();
        self.data.with(|knowledge| {
            let provider = provider::provider(&values, knowledge, provider).ok()?;
            facts(resolved, knowledge, &provider, model).0.window.value
        })
    }
}

/// 一个会话的路由。
struct Route {
    /// 自己（施工 Q-2）：旁路请求在派出去的任务里换人、退会话的模型，要带着整个路由走。
    me: Weak<Route>,
    shared: Routes,
    /// 挑 key、换会话头照它（[`ForSession::seed`]，施工 FC-1）。
    seed: SessionId,
    /// Responses 会话标识（施工 RCA-2）：照 [`Route::seed`] 造路由时算好，主请求、旁路请求共用。
    thread: Arc<str>,
    /// 驱动的占位：取自会话的策略快照，换快照时跟着换（施工 P-1 三补）。
    texts: RwLock<DriverTexts>,
    /// 供应商自己的联网工具（设计 72，`search.rs`）：模型这边给不给得了、快照钉着要声明的。
    search: search::Held,
    blobs: Blobs,
    /// 钉着的：引用、池里的成员、上一次解析出来的模型、限额、换过去的 key、要接着说的那一个。发出去的任务说完了也要改它
    /// （成了才钉，施工 8-9），所以放在 `Arc` 里。
    pinned: Arc<Mutex<Pinned>>,
    /// 主请求编好的历史（施工 V-42，[`miyu_drivers::Memo`]）：前后两次请求前面没变的那一大段接着用，不再整段重新转成 JSON。
    /// 没有主请求满 3 分钟放掉（施工 LW-3，[`Kept`]）；会话退下时跟着路由一起放。只在内存里。
    memo: Arc<Kept>,
}

/// 一个会话钉着的（施工 8-6、8-8、8-9）。
struct Pinned {
    /// 会话的引用：模型或 `@池`。解析不出、退回 `models.chat` 的，以后钉在它上面；`models.chat` 也没配的是空的。
    reference: Option<String>,
    /// 引用是钉住的池的：钉着的那个成员（成了才换，施工 8-9）。别的没有。
    member: Option<Member>,
    /// 上一次解析出来的模型：运行日志的 `request` 那一行写它。
    last: Model,
    /// 交给内核的限额：造端口时定，钉住的池钉着的成员换了跟着换（施工 8-9）。
    limits: Limits,
    /// 上一次主请求收到过增量、然后出错的那一个（施工 8-9，第四条第 3 条）：下一次主请求不挑，还发给它。说完了就放开。
    sticky: Option<Candidate>,
    /// 会话记的思考强度（施工 SM-1）：造端口时照内核从日志算的，回合开始换成内核交的。真发的那个模型有这一档才用它。
    effort: Option<String>,
    /// 会话的上下文上限（施工 CTX-1）：造端口时照内核从日志算的，变了 actor 交（[`ModelPort::cap`]）。`limits` 存的是模型自己的，
    /// 交出去时才套它，换模型、池换了成员都不用另记。
    context: Option<u64>,
    /// 会话钉的看图模型（施工 VM-1）：造端口时照内核从日志算的，回合开始换成内核交的；一轮里换了的这一轮剩下的转述照旧。
    vision: Option<String>,
    /// 最近一次定下的配置：造端口时的、回合开始冻结的（施工 8-18）。给头看的那一档照它查配置的默认。
    config: TurnConfig,
}

impl ModelPort for Route {
    fn retext(&self, texts: DriverTexts) {
        *self.texts.write().unwrap_or_else(PoisonError::into_inner) = texts;
    }

    fn search_offer(&self) -> Option<miyu_policy::SearchOffer> {
        self.search.offered()
    }

    fn declare(&self, snapshot: &miyu_policy::Snapshot) {
        self.search.update(snapshot);
    }

    fn model(&self) -> Model {
        self.lock().last.clone()
    }

    fn reference(&self) -> Option<String> {
        self.lock().reference.clone()
    }

    /// 生效的窗口取模型的和会话上限里小的（施工 CTX-1，设计 68）：压缩线照它算。
    fn limits(&self) -> Limits {
        let pinned = self.lock();
        pinned.limits.clone().capped(pinned.context)
    }

    fn cap(&self, context: Option<u64>) {
        self.lock().context = context;
    }

    fn turn(
        &self,
        config: &TurnConfig,
        reference: Option<&str>,
        effort: Option<&str>,
        vision: Option<&str>,
    ) -> Option<Replaced> {
        self.lock().vision = vision.map(str::to_string);
        self.begin(config, reference, effort)
    }

    fn effort(&self) -> Option<EffortInUse> {
        self.shown_effort()
    }

    fn upcoming(
        &self,
        config: &TurnConfig,
        reference: Option<&str>,
        effort: Option<&str>,
    ) -> Option<crate::shown::Next> {
        self.foresee(config, reference, effort)
    }

    /// 一轮结束（施工 QU-1，`route/quota.rs`）：在后台查一次上一次解析出来的那一家的额度。
    fn turn_ended(&self) {
        let (provider, config) = {
            let pinned = self.lock();
            (
                pinned.last.endpoint.as_str().to_string(),
                pinned.config.clone(),
            )
        };
        if provider != NONE {
            quota::refresh(Arc::clone(&self.shared.data), config, provider);
        }
    }

    /// 替看不了图的模型看图（施工 8-17，`route/sight.rs`）：经一次性入口发给会话钉的看图模型（施工 VM-1），没钉的发给这一轮的
    /// `models.vision`。
    fn describe(&self, request: Request, config: &TurnConfig, sight: Sight) {
        let pinned = self.lock().vision.clone();
        let shared = (self.shared.clone(), self.blobs.clone());
        sight::spawn(shared, request, config, pinned, sight);
    }

    fn call(
        &self,
        _: Seq,
        request: Request,
        config: &TurnConfig,
        reports: Reports,
        cancel: Cancel,
    ) {
        // 登记过的辅助请求照档位用池，在派出去的任务里换人、退会话的模型（施工 Q-2，`route/side.rs`）。
        if let Some(registered) = side::registered(reports.purpose())
            && let Some(me) = self.me.upgrade()
        {
            side::spawn(me, registered, config, request, reports, cancel);
            return;
        }
        let main = reports.purpose().is_none();
        match self.choose(config, main, request.used) {
            Ok(chosen) => send::spawn(chosen, request, reports, cancel),
            Err(error) => refused(reports, error),
        }
    }
}

/// 挑不出能发的：没有模型的记一行 `WARN no model`，全在冷却的带上最早恢复的那一个还要多久；照出错报说完了。
fn refused(reports: Reports, error: Unsent) {
    match error {
        Unsent::NoModel(NoModel(message)) => {
            tracing::warn!(target: TARGET, why = %message, "no model");
            reports.ended(None, Some(unsent(ErrorClass::NoModel, message)), None, None);
        }
        Unsent::TooLong(message) => {
            reports.ended(
                None,
                Some(unsent(ErrorClass::ContextTooLong, message)),
                None,
                None,
            );
        }
        Unsent::Cooling { message, wait_ms } => {
            // 最早恢复的那一个还要多久也记进出错，给头说什么时候回来（施工 3-5 四补）。
            let error = CallError {
                retry_after_ms: Some(wait_ms),
                ..unsent(ErrorClass::Cooling, message)
            };
            reports.ended(None, Some(error), Some(wait_ms), None);
        }
    }
}

impl Route {
    fn lock(&self) -> MutexGuard<'_, Pinned> {
        lock(&self.pinned)
    }

    /// 这一次请求发给谁、带哪个 key，照这一轮的配置 `config`。钉着的引用解析不出（供应商、池删了，池空了）的退回这一轮
    /// 的 `models.chat`，以后钉在它上面；排候选、挑一个、备好都调底子（`route/base.rs`）。`main`：主请求才认「说到一半
    /// 断了还发给它」。
    fn choose(
        &self,
        config: &TurnConfig,
        main: bool,
        used: Option<u64>,
    ) -> Result<send::Chosen, Unsent> {
        let values = config.resolved.values();
        let routes = &self.shared;
        let resolve = |text: &str| routes.resolve(&values, text);
        let mut pinned = self.lock();
        let resolved = match pinned.reference.as_deref().map(resolve) {
            Some(Ok(resolved)) => resolved,
            stale => {
                let chat = provider::chat(&values);
                let resolved = match (&chat, stale) {
                    (Some(chat), _) => resolve(chat)?,
                    (None, Some(Err(error))) => return Err(error.into()),
                    (None, _) => return Err(NoModel(NOT_CONFIGURED.to_string()).into()),
                };
                pinned.reference = chat;
                pinned.member = None;
                resolved
            }
        };
        let seat = Seat {
            seed: self.seed.as_str(),
            held: pinned.member.as_ref(),
            sticky: pinned.sticky.as_ref().filter(|_| main),
            used: used.filter(|_| main),
        };
        let (picked, pins) = routes.pick(config, &values, &resolved, &seat)?;
        pinned.last = model_of(&picked.choice.target);
        let effort = pinned.effort.clone();
        drop(pinned);
        let texts = self
            .texts
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let ready = routes.ready(config, &picked.choice, texts, None, effort.as_deref())?;
        Ok(send::Chosen {
            thread: Arc::clone(&self.thread),
            ready: self.search.declared_on(ready, main),
            blobs: self.blobs.clone(),
            memo: main.then(|| Arc::clone(&self.memo)),
            tried: send::Tried {
                picked,
                pinned: Arc::clone(&self.pinned),
                config: Arc::clone(config),
                main,
                pins,
            },
        })
    }
}

/// 拿着钉着的那一份：锁坏了照样用（里面只是几样记着的，没有写到一半的）。
fn lock(pinned: &Mutex<Pinned>) -> MutexGuard<'_, Pinned> {
    pinned.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 扩展提供的驱动这时接不上（施工 MD-1，设计 66 第八节第 5 条）：这家供应商用不了，绝不退回内置驱动。核心还没装扩展驱动的
/// 通道（[`ModelData::on_drivers`]：测试、第一次接入）、通道在却造不出的都这样（施工 MD-2）。
pub(crate) fn unbuilt(provider: &miyu_models::provider::Provider) -> String {
    format!(
        "driver \"{}\" of provider {:?} is provided by an extension, which isn't connected yet",
        provider.driver.as_str(),
        provider.id
    )
}

/// 没发出去就说完的：分类、原话，没有状态码。
fn unsent(class: ErrorClass, message: String) -> CallError {
    CallError {
        class,
        message,
        status: None,
        retry_after_ms: None,
    }
}

/// 记进 `model.called` 的端点和模型。
fn model_of(target: &Target) -> Model {
    match (
        ProviderId::parse(&target.provider.id),
        ModelName::parse(&target.model),
    ) {
        (Ok(endpoint), Ok(model)) => Model { endpoint, model },
        _ => none(),
    }
}

/// 还没有模型、引用解析不出时的限额：模型是 `none`，别的都没有（不主动压）。
fn nothing() -> Limits {
    Limits {
        model: none(),
        window: None,
        max_output: None,
        images: None,
        blind: false,
        identity: None,
    }
}

/// 还没有模型时写的：端点、模型都是 `none`。轮换的池也写它（「怎么走」第三条第 7 条：每次请求的模型都不一样；
/// 用量照最近一次实测起算，本地估只算新增的那一截，施工 CT-3）。
fn none() -> Model {
    Model {
        endpoint: ProviderId::parse(NONE)
            .unwrap_or_else(|e| unreachable!("「{NONE}」合端点编号的写法：{e}")),
        model: ModelName::parse(NONE)
            .unwrap_or_else(|e| unreachable!("「{NONE}」合模型名的写法：{e}")),
    }
}

/// 一张图怎么算：照档案。
fn images(tokens: Option<ImageTokens>) -> Option<Arc<dyn ImagePrice>> {
    match tokens? {
        ImageTokens::DeepSeek => Some(Arc::new(DeepSeekImages)),
    }
}
