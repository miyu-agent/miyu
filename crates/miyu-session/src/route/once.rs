//! 模型调用口的一次性入口（`internal/blueprint/models.md`「怎么走」第十二条第 4 到 7 条，施工 8-20）：发一次、拿整段回答和
//! 用量，不属于哪个会话。和会话的路由是同一个 [`Routes`]（核心经 `Models::one_shot()` 拿到），挑、发、记冷却都调底子，
//! 冷却表、池的指针两个入口共用。
//!
//! 1. 先等目录读完。写了引用的照这一刻不算项目配置的最终值认（`record`，解析不出是 `unknown_model`），再解析；没写的照
//!    `models.chat`（没配、解析不出是 `no_model`）。
//! 2. 照底子挑一个候选：key 照用途钉，没有换过去的 key、没有说到一半断了的；钉住的池第一次照指针取成员，这一次里出错
//!    从刚才那个往下绕。另定了思考强度的（`Ask::effort`，施工 MC-2）每挑一个照它判一次，和会话记的那一档同一个规矩。
//! 3. 交进去的图，挑中的模型不收图的：不发，交 `model_failed`（`other`），不记冷却、不换。
//! 4. 发：没有人叫停，增量拼成正文（`once/reply.rs`），不往外推；要边收边看的（[`OneShot::call_watching`]，施工 R-21：整理
//!    给头实时画）正文的每一段另交给调的一方，换了端点重来的先说一声。成了交回正文、真发给的供应商和模型、用量。
//! 5. 出错了、底子说换了端点、别的候选这时就能用的：当场换下一个，最多换 [`FAILOVERS`] 次。只剩等的、只有一个候选的、
//!    不换的分类：不等，交 `model_failed`。收到过增量才出错的也换（交给底子的「说到一半断了」是假的）：半截没人看到。
//! 6. 记一行 `INFO model call`（成了）或 `INFO model call failed`（没成），目标 `miyu::session`，不带会话编号。
//! 7. 记账（施工 8-15，`models.md`「怎么走」第九条第 4 条）：每发出去一次（换端点再来的也算一次），照真发的那个模型的
//!    价格算好金额，记进日志 `journal.jsonl` 和用量汇总（`usage.oneshot`），不记会话。写不进去的记一行
//!    `WARN usage not indexed purpose=… error=…`，照样交回答。

mod reply;
mod side;

use std::borrow::Cow;
use std::collections::BTreeSet;

use miyu_http::Progress;
use miyu_kernel::accumulate::{Delta, Kind};
use miyu_kernel::block::Block;
use miyu_kernel::event::{CallError, ErrorClass, Usage};
use miyu_kernel::request::{Message, Request};
use miyu_models::pools::Member;
use miyu_models::price::Tariff;
use miyu_models::provider::{self, NOT_CONFIGURED, NoModel, Target};
use miyu_models::reference::{empty_fixed_pool, record};
use miyu_store::blob::Blobs;
use miyu_store::usage::OneShotCall;

use super::Routes;
use super::base::Seat;
use super::choice::{Choice, Unsent};
use super::exchange::{Exchanged, exchange};
use super::lists::listing_texts;
use crate::TARGET;
use crate::blocking::blocking;
use crate::clock::wall_now;
use crate::config::TurnConfig;
use reply::Reply;

/// 一次调用里出错换端点最多换几次：和会话一轮里再来的次数一样（`kernel/session.md`「出错再来」）。
const FAILOVERS: usize = 5;

/// 一次性入口（施工 8-20）：核心一份，可以复制。
#[derive(Clone)]
pub struct OneShot {
    answering: Answering,
}

/// 照什么答：路由；测试里照剧本（`testkit::Script::once`）。
#[derive(Clone)]
enum Answering {
    Routes(Routes),
    #[cfg(any(test, feature = "testkit"))]
    Scripted(Scripted),
}

/// 照剧本答的：交进去的问，交回正文，或者卡住不答。
#[cfg(any(test, feature = "testkit"))]
pub(crate) type Scripted = std::sync::Arc<dyn Fn(&Ask) -> Result<Said, Unanswered> + Send + Sync>;

/// 剧本这一问怎么答。
#[cfg(any(test, feature = "testkit"))]
pub(crate) enum Said {
    /// 整段正文。
    Text(String),
    /// 一直不回，直到调的一方放弃（叫停时 future 被丢掉）。
    Holds,
}

/// 交进去的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// 模型 `<供应商>/<模型>` 或 `@池`；没有的照这一刻的 `models.chat`。
    pub model: Option<String>,
    /// 用途：一个短名字（例如 `vision`、`platform`），记运行日志，key 照它钉。
    pub purpose: String,
    /// system；空的不发。
    pub system: String,
    /// 几条消息，照先后：`user`、`assistant`，`user` 可以带图。不带工具。
    pub messages: Vec<Message>,
    /// 最多输出多少 token；没有的照供应商的默认。
    pub max_tokens: Option<u32>,
    /// 这一次另定的思考强度（施工 MC-2，`models.md`「怎么走」第十一条第 3 条），规整过的名字：每挑一个候选照
    /// `miyu_models::effort::held` 判，那个模型这时有这一档的照它，没有的照它配置的最终值，不算错。没有的只照配置，请求
    /// 一个字节不变。
    pub effort: Option<String>,
    /// 记账时挂哪个场所（施工 UC-2）：`model.call` 带了会话的是那个会话的场所；没有的不挂。
    pub venue: Option<String>,
}

/// 交回的：整段回答。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// 正文：正文块的字照先后接起来，思考不要；没有正文的是空字。
    pub text: String,
    /// 真发给的供应商编号（换过端点的是最后成了的那一个）。
    pub provider: String,
    /// 真发给的模型名。
    pub model: String,
    /// 用量；供应商没报的没有。
    pub usage: Option<Usage>,
}

/// 边收边看的一样（施工 R-21，[`OneShot::call_watching`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watched<'a> {
    /// 正文的一段（思考的不交）。
    Text(&'a str),
    /// 换了端点，从头再来：之前交的那几段作废。
    Restart,
}

/// 没答成（「怎么走」第十二条第 5 条）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unanswered {
    /// 写了的引用解析不出：原话。
    UnknownModel(String),
    /// 没有能用的模型：原话。
    NoModel(String),
    /// 候选不止一个、全在冷却，没发。
    Cooling {
        /// 原话：每个候选为什么、到什么时候。
        message: String,
        /// 最早恢复的那一个还要等多少毫秒。
        wait_ms: u64,
    },
    /// 发了、出错了（换不了、换够了），或者模型不收图、增量对不上、编码要的 blob 取不出来：和 `model.called` 的一样。
    Failed(CallError),
}

impl Unanswered {
    /// 协议上的原因码：`unknown_model`、`no_model`、`cooling`、`model_failed`。
    pub fn reason(&self) -> &'static str {
        match self {
            Unanswered::UnknownModel(_) => "unknown_model",
            Unanswered::NoModel(_) => "no_model",
            Unanswered::Cooling { .. } => "cooling",
            Unanswered::Failed(_) => "model_failed",
        }
    }
}

impl From<NoModel> for Unanswered {
    fn from(NoModel(message): NoModel) -> Unanswered {
        Unanswered::NoModel(message)
    }
}

impl From<Unsent> for Unanswered {
    fn from(unsent: Unsent) -> Unanswered {
        match unsent {
            Unsent::NoModel(no_model) => no_model.into(),
            Unsent::Cooling { message, wait_ms } => Unanswered::Cooling { message, wait_ms },
            Unsent::TooLong(message) => Unanswered::Failed(CallError {
                class: ErrorClass::ContextTooLong,
                message,
                status: None,
                retry_after_ms: None,
            }),
        }
    }
}

impl OneShot {
    /// 在 `routes` 上的一次性入口：冷却表、池的指针和它造的会话的路由共用。
    pub fn new(routes: Routes) -> OneShot {
        OneShot {
            answering: Answering::Routes(routes),
        }
    }

    /// 照剧本答的（测试的端口，`testkit::Script::once`）：不经路由，不记账。
    #[cfg(any(test, feature = "testkit"))]
    pub(crate) fn scripted(answer: Scripted) -> OneShot {
        OneShot {
            answering: Answering::Scripted(answer),
        }
    }

    /// 发一次：照这一次的配置 `config`（一次性的照这一刻不算项目配置的最终值），图从 `blobs` 取。
    /// 记一行运行日志。
    ///
    /// # Errors
    ///
    /// 没答成的四种（[`Unanswered`]）。
    pub async fn call(
        &self,
        config: &TurnConfig,
        blobs: &Blobs,
        ask: Ask,
    ) -> Result<Answer, Unanswered> {
        self.call_watching(config, blobs, ask, &mut |_| {}).await
    }

    /// 同 [`OneShot::call`]，正文的每一段边收边交给 `watch`，换了端点重来的先交一个 `Watched::Restart`（施工 R-21）。
    ///
    /// # Errors
    ///
    /// 同 [`OneShot::call`]。
    pub async fn call_watching(
        &self,
        config: &TurnConfig,
        blobs: &Blobs,
        ask: Ask,
        watch: &mut (dyn FnMut(Watched<'_>) + Send),
    ) -> Result<Answer, Unanswered> {
        let purpose = ask.purpose.clone();
        let answered = self.answer(config, blobs, ask, watch).await;
        match &answered {
            Ok(answer) => {
                let input = answer.usage.map(|usage| usage.input());
                tracing::info!(
                    target: TARGET,
                    purpose = purpose.as_str(),
                    provider = answer.provider.as_str(),
                    model = answer.model.as_str(),
                    input,
                    output = answer.usage.map(|usage| usage.output),
                    "model call"
                );
            }
            Err(unanswered) => {
                let class = match unanswered {
                    Unanswered::Failed(error) => Some(error.class.as_str()),
                    _ => None,
                };
                tracing::info!(
                    target: TARGET,
                    purpose = purpose.as_str(),
                    reason = unanswered.reason(),
                    class,
                    "model call failed"
                );
            }
        }
        answered
    }

    /// 见模块的说明，不记日志。
    async fn answer(
        &self,
        config: &TurnConfig,
        blobs: &Blobs,
        ask: Ask,
        watch: &mut (dyn FnMut(Watched<'_>) + Send),
    ) -> Result<Answer, Unanswered> {
        #[cfg_attr(
            not(any(test, feature = "testkit")),
            expect(
                clippy::infallible_destructuring_match,
                reason = "正式构建没有剧本那一支，测试构建有"
            )
        )]
        let routes = match &self.answering {
            Answering::Routes(routes) => routes,
            #[cfg(any(test, feature = "testkit"))]
            Answering::Scripted(answer) => {
                let text = match answer(&ask)? {
                    Said::Text(text) => text,
                    Said::Holds => std::future::pending::<String>().await,
                };
                watch(Watched::Text(&text));
                return Ok(Answer {
                    text,
                    provider: "script".to_string(),
                    model: "script".to_string(),
                    usage: None,
                });
            }
        };
        routes.data.wait().await;
        let values = config.resolved.values();
        // 明写的固定池是空的，当成没写（施工 SIDE-1）：照 `models.chat`。只记一行运行日志。
        let asked = ask
            .model
            .filter(|text| match empty_fixed_pool(&values, text) {
                Some(pool) => {
                    tracing::info!(target: TARGET, pool, "empty pool fallback");
                    false
                }
                None => true,
            });
        let text = match asked {
            Some(text) => {
                record(&values, &text).map_err(|NoModel(why)| Unanswered::UnknownModel(why))?;
                text
            }
            None => provider::chat(&values).ok_or_else(|| NoModel(NOT_CONFIGURED.to_string()))?,
        };
        let resolved = routes.resolve(&values, &text)?;
        let images = ask.messages.iter().any(has_image);
        let request = Request {
            tools: Vec::new(),
            system: ask.system,
            messages: ask.messages,
            stable: 0,
            continuation: false,
            described: Default::default(),
            output_cap: None,
            used: None,
            tail: None,
        };
        let texts = listing_texts().map_err(|why| Unanswered::Failed(other(why)))?;
        let mut held: Option<Member> = None;
        let mut switched = 0;
        loop {
            let seat = Seat {
                seed: &ask.purpose,
                held: held.as_ref(),
                used: None,
                sticky: None,
            };
            let (picked, _) = routes.pick(config, &values, &resolved, &seat)?;
            held.clone_from(&picked.choice.member);
            let ready = routes.ready(
                config,
                &picked.choice,
                texts.clone(),
                ask.max_tokens,
                ask.effort.as_deref(),
            )?;
            if images && !ready.call.inputs.images {
                return Err(Unanswered::Failed(no_images(&picked.choice)));
            }
            if switched > 0 {
                watch(Watched::Restart);
            }
            let mut reply = Reply::default();
            // 正文是哪几块：思考的字不交出去。
            let mut texts = BTreeSet::new();
            let exchanged = exchange(
                &ready,
                Cow::Borrowed(&request),
                None,
                blobs,
                crate::timing::Lead::default(),
                std::future::pending(),
                |progress| {
                    if let Progress::Delta(delta) = &progress {
                        match delta {
                            Delta::Start {
                                index,
                                kind: Kind::Text,
                            } => {
                                texts.insert(*index);
                            }
                            Delta::Text { index, text } if texts.contains(index) => {
                                watch(Watched::Text(text));
                            }
                            _ => {}
                        }
                    }
                    reply.take(progress);
                },
            )
            .await;
            if let (true, Exchanged::Ended { usage, .. }) = (reply.sent(), &exchanged) {
                let spent = Spent {
                    venue: ask.venue.as_deref(),
                    purpose: &ask.purpose,
                    target: &picked.choice.target,
                };
                spent.record(routes, *usage, ready.tariff.as_ref()).await;
            }
            let classified = match exchanged {
                Exchanged::Missing(error) => {
                    picked.failed(&error.class, None, false);
                    return Err(Unanswered::Failed(error));
                }
                Exchanged::Cancelled => unreachable!("没有人叫停：std::future::pending 不会完成"),
                Exchanged::Ended {
                    usage, error: None, ..
                } => {
                    picked.succeeded();
                    return reply.answer(&picked.choice.target, usage);
                }
                Exchanged::Ended {
                    error: Some(classified),
                    ..
                } => classified,
            };
            // 池的成员回了 404：后台确认它是不是下架了（施工 8-23）。
            picked.check_gone(config, classified.error.status);
            let switch = picked.failed(
                &classified.error.class,
                classified.error.retry_after_ms,
                false,
            );
            if !switch.failover || switch.wait_ms.is_some() || switched == FAILOVERS {
                return Err(Unanswered::Failed(classified.error));
            }
            switched += 1;
        }
    }
}

/// 发出去了的一次：记在谁的账上、用途、真发给的。
struct Spent<'a> {
    venue: Option<&'a str>,
    purpose: &'a str,
    target: &'a Target,
}

impl Spent<'_> {
    /// 记账：照价格算好金额，在阻塞线程里写进日志 `journal.jsonl` 和用量汇总。没交用量汇总的（测试里）不记。
    async fn record(&self, routes: &Routes, usage: Option<Usage>, tariff: Option<&Tariff>) {
        let Some(ledger) = routes.data.ledger() else {
            return;
        };
        let call = OneShotCall {
            purpose: self.purpose.to_string(),
            endpoint: self.target.provider.id.clone(),
            model: self.target.model.clone(),
            usage,
            cost: tariff
                .zip(usage.as_ref())
                .and_then(|(tariff, usage)| tariff.cost(usage)),
            venue: self.venue.map(str::to_string),
        };
        let purpose = self.purpose.to_string();
        blocking(move || {
            if let Err(error) = ledger.one_shot(wall_now(), &call) {
                tracing::warn!(target: TARGET, purpose = purpose.as_str(), error = %error, "usage not indexed");
            }
        })
        .await;
    }
}

/// 这条消息带图。
fn has_image(message: &Message) -> bool {
    match message {
        Message::User { blocks } => blocks.iter().any(|block| matches!(block, Block::Image(_))),
        Message::Assistant { .. } | Message::Tool { .. } => false,
    }
}

/// 挑中的模型不收图：不发。
fn no_images(choice: &Choice) -> CallError {
    let name = format!("{}/{}", choice.target.provider.id, choice.target.model);
    other(format!("model {name:?} does not take images"))
}

/// 分类「其他」、没有状态码的一句。
fn other(message: String) -> CallError {
    CallError {
        class: ErrorClass::Unclassified,
        message,
        status: None,
        retry_after_ms: None,
    }
}
