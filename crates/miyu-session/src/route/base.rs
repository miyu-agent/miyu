//! 模型调用口的底子（`internal/blueprint/models.md`「怎么走」第十二条第 1 条，施工 8-20 从会话的路由里拆出来）：会话入口
//! （`route.rs` 的 `Route`）和一次性入口（`route/once.rs` 的 [`super::OneShot`]）都只调它。冷却表、池的指针在核心一份的
//! 模型资料里（`route/shared.rs`），两个入口共用：会话撞了 429，同一时刻的一次性调用自动避开那个端点，反过来也一样。
//!
//! - 挑（[`Routes::pick`]）：照解析出的模型或 `@池` 排候选（`route/choice.rs`、`route/pool.rs`，第四条那张表），取排在最前、
//!   没在冷却的（`choice::pick`）。交回挑中的这一次（[`Picked`]，`route/ended.rs`）：发给谁、别的候选是谁，说完了照它记
//!   冷却、说换没换端点。
//! - 备好（[`Routes::ready`]）：照真发的那个模型查资料、挑思考强度（会话记的这个模型有的照它，不然照配置的默认，
//!   `route/effort.rs`）、挑客户端（地址落在本机的不走代理），造驱动
//!   和这一次的调用（[`Ready`]），带上它的价格（施工 8-15：说完了照用量算金额）。
//! - 发：`route/exchange.rs`。
//!
//! 底子不认会话，只认「谁在挑」（[`Seat`]）：会话交它自己的，一次性的种子是用途，别的都没有。

use std::sync::Arc;
use std::time::Duration;

use miyu_config::Values;
use miyu_drivers::{Call, Driver, DriverTexts};
use miyu_http::{Client, Endpoint, is_loopback_url};
use miyu_kernel::id::ModelName;
use miyu_kernel::origin::Model;
use miyu_models::cooldown::Candidate;
use miyu_models::facts::{Facts, facts};
use miyu_models::pools::{Member, Strategy};
use miyu_models::price::Tariff;
use miyu_models::provider::NoModel;
use miyu_models::reference::{Resolved, resolve};

use super::choice::{self, Choice, Unsent};
use super::ended::Picked;
use super::exchange::Learn;
use super::extension::Reached;
use super::sent_headers::Waiting;
use super::{Routes, model_of};
use crate::clock::wall_now;
use crate::config::TurnConfig;

/// 谁在挑（施工 8-20）：底子只认这四样。
pub(super) struct Seat<'a> {
    /// 档案另配的头照它换（施工 8-14）：会话编号，或者一次性调用的用途。
    pub(super) seed: &'a str,
    /// 钉住的池钉着的成员：从它起排。没有的（一次性的第一次、还没钉上的）取指针指的。
    pub(super) held: Option<&'a Member>,
    /// 说到一半断了的那一个：不挑，还发给它。只有会话的主请求有。
    pub(super) sticky: Option<&'a Candidate>,
    /// 这份请求的用量（施工 Q-4 上，`Request::used`）：窗口比它小的候选不挑、出错也不换过去。只有会话的主请求有。
    pub(super) used: Option<u64>,
}

/// 备好了的这一次：发给谁、怎么编码、空闲多久算断，报了上限记到哪。
pub(super) struct Ready {
    /// 照地址挑的客户端。
    pub(super) client: Client,
    /// 记进 `model.called` 的端点和模型。
    pub(super) model: Model,
    /// 地址、key 的值、现在就换得好的另配的头。
    pub(super) endpoint: Endpoint,
    /// 另配的头里用到这一次请求的值的（施工 PH-3）：发的那一刻照这一次的调用填、挂上（`exchange.rs`）。
    pub(super) waiting: Waiting,
    /// 驱动：照真发的那个模型的驱动造（施工 8-12、8-14），开关照档案和目录，占位照交进来的；扩展提供的经端口发（施工 MD-2）。
    pub(super) speaker: Speaker,
    /// 驱动的占位（交进来的那一份）：blob 没了的图片、文件换成的那一句照它写（施工 BL-1，`exchange/gone.rs`）。
    pub(super) texts: DriverTexts,
    /// 这一次的调用：模型名、输出上限、能收什么、思考强度。
    pub(super) call: Call,
    /// 等的基数（[`super::IDLE`]）：只定说完以后再等的那一截、读出错的响应体时每一片等多久。
    pub(super) idle: Duration,
    /// 报了上限时记到哪。
    pub(super) learn: Learn,
    /// 这个模型的价格（施工 8-15）：说完了照用量算金额。资料里没有价格的没有。
    pub(super) tariff: Option<Tariff>,
    /// 占位工具（施工 8-14 补）：档案点名的名字 + 给模型看的说明。工具面里缺哪件补哪件（`placeholder.rs`）；空的不动。
    pub(super) placeholders: Vec<(String, String)>,
    /// 这个端点给得了供应商自己的联网工具（设计 72，施工 DSR-3，`search.rs`）：会话的主请求照它带上快照钉着要声明的。里面
    /// 是档案写的那一档思考强度：声明了、这一次又没有定强度的照它明着写。给不了的没有。
    pub(super) search: Option<String>,
    /// 本次实际端点和模型是否支持客户端检索（施工 LL-4）。
    pub(super) native_search: bool,
}

/// 这一次谁来编、谁来发（施工 MD-2）。
pub(super) enum Speaker {
    /// 内置的驱动：核心编码，`miyu-http` 发。
    Builtin(Box<dyn Driver>),
    /// 扩展提供的：经端口交给扩展（`route/extension.rs`）。
    Extension(Box<Reached>),
}

impl Routes {
    /// 引用 `text` 这一轮指到哪，照这一轮的配置 `values` 和手头的资料。
    pub(super) fn resolve(&self, values: &Values, text: &str) -> Result<Resolved, NoModel> {
        self.data.with(|knowledge| resolve(values, knowledge, text))
    }

    /// 照 `resolved` 排候选、挑一个（第四条）。交回挑中的这一次，和引用是不是钉住的池。
    pub(super) fn pick(
        &self,
        config: &TurnConfig,
        values: &Values,
        resolved: &Resolved,
        seat: &Seat<'_>,
    ) -> Result<(Picked, bool), Unsent> {
        let (mut choices, pins) = match resolved {
            Resolved::Model(target) => (self.choices(config, target, None, seat)?, false),
            Resolved::Pool(pool) => (
                self.members(config, values, pool, seat)?,
                pool.strategy == Strategy::Pin,
            ),
        };
        if let Some(used) = seat.used {
            choices = self.fitting(config, choices, used)?;
        }
        let (at, probing) = choice::pick(&choices, seat.sticky, &self.data, wall_now())?;
        let choice = choices.remove(at);
        // 探的那一个不留别的候选（施工 Q-4 下）：失败了不再往下换。
        let others = match probing {
            true => Vec::new(),
            false => choices.into_iter().map(Choice::who).collect(),
        };
        let picked = Picked {
            routes: self.clone(),
            choice,
            others,
            pool: matches!(resolved, Resolved::Pool(_)),
        };
        Ok((picked, pins))
    }

    /// 挑定了 `choice`：照真发的那个模型查资料、换驱动（施工 8-14），温度（施工 8-22）照配置的默认，思考强度照会话记的
    /// `session`（这个模型有的，施工 SM-1；一次性入口交的是调的一方另定的那一档，施工 MC-2）、再照配置的默认，驱动的
    /// 占位是 `texts`，占位工具照档案（8-14 补），输出上限 `max_output`（没有的照供应商的默认；一定要写的驱动照模型资料
    /// 的最大输出，资料也没有的驱动自己兜底，施工 8-12；档案声明了 `fill_output_limit` 的 `openai-chat` 也照模型资料带，
    /// 资料没有的不带，施工 MO-1）。
    pub(super) fn ready(
        &self,
        config: &TurnConfig,
        choice: &Choice,
        texts: DriverTexts,
        max_output: Option<u32>,
        session: Option<&str>,
    ) -> Result<Ready, NoModel> {
        let target = &choice.target;
        let model = ModelName::parse(&target.model).map_err(|error| NoModel(error.to_string()))?;
        // 驱动、开关照真发的那个模型（施工 8-14）：同一家里的模型可以各走各的驱动，没有驱动的这个模型当场 `no_model`。
        let (facts, speaking): (Facts, _) = self.data.with(|knowledge| {
            let (facts, _) = facts(&config.resolved, knowledge, &target.provider, &target.model);
            let speaking =
                target
                    .provider
                    .for_model(&target.model, &facts.wire, &knowledge.profiles.npm);
            (facts, speaking)
        });
        let speaking = speaking?;
        let mut endpoint = choice.endpoint.clone();
        // 模型自己的地址（施工 GO-1）：一家按协议分地址的，照真发的这个模型换，key、头照这一家的。
        if let Some(url) = speaking.moved_address(&target.provider) {
            endpoint.base_url = url.to_string();
        }
        // 思考强度：会话记的这个模型有的照它（施工 SM-1），不然照配置的默认（施工 8-18，已经照档位查过）。
        let effort = miyu_models::effort::held(session, facts.levels())
            .map(str::to_string)
            .or_else(|| facts.effort.value.clone());
        // 地址落在本机的不走代理（施工 8-11 补）：和探本机的服务、拉列表一样。
        let client = match is_loopback_url(&endpoint.base_url) {
            true => self.direct.clone(),
            false => self.client.clone(),
        };
        use miyu_models::provider::Driver as Protocol;
        Ok(Ready {
            native_search: matches!(
                speaking.driver,
                Protocol::Anthropic | Protocol::OpenAiResponses
            ) && miyu_models::facts::native_tool_search(
                &config.resolved,
                &target.provider.id,
                &target.model,
            ),
            client,
            texts: texts.clone(),
            search: miyu_models::provider_search::offered(&speaking, effort.as_deref())
                .map(|search| search.effort.clone()),
            model: model_of(target),
            endpoint,
            // 照真发的这个模型的窗口、最大输出（和这一轮的限额同一个来源，`turn.rs` 的 `limits`）。
            waiting: Waiting::new(
                choice.waiting.clone(),
                facts.window.value,
                facts.max_output.value,
            ),
            // 占位工具（施工 8-14 补）：档案点名了哪几件，说明是资源目录里那一句。
            placeholders: speaking.placeholder_specs(self.data.placeholder_tool()),
            speaker: match (&choice.extension, speaking.driver.extension()) {
                (Some(reach), Some(driver)) => Speaker::Extension(Box::new(Reached {
                    driver: driver.clone(),
                    port: self
                        .data
                        .drivers()
                        .ok_or_else(|| NoModel(super::unbuilt(&speaking)))?,
                    reach: reach.clone(),
                    texts,
                    asker: None,
                })),
                _ => Speaker::Builtin(
                    speaking
                        .build(texts)
                        .ok_or_else(|| NoModel(super::unbuilt(&speaking)))?,
                ),
            },
            idle: self.idle,
            call: Call {
                model,
                max_output: max_output.or_else(|| {
                    let written = facts
                        .max_output
                        .value
                        .filter(|_| speaking.fills_max_output())?;
                    Some(u32::try_from(written).unwrap_or(u32::MAX))
                }),
                inputs: facts.driver_inputs(),
                effort,
                // 温度照这个模型配置的默认（施工 8-22），已经查过这个模型收、不超过它走的驱动的上限。
                temperature: facts.temperature.value,
                hosted: Vec::new(),
                // 有思考档位的会思考（施工 ME-2）：openai-responses 照它没定强度也要加密的思考。
                thinks: !facts.levels().is_empty(),
                discovery: None,
                prompt_cache_key: None,
            },
            learn: Learn {
                data: Arc::clone(&self.data),
                provider: target.provider.id.clone(),
                model: target.model.clone(),
                window: facts.window.value,
            },
            // 价格照这一轮冻结的配置、真发的那个模型的资料（施工 8-15）：手写的照配置服务说的文件写出处。
            tariff: Tariff::of(&facts, &|layer| config.file(layer)),
        })
    }
}
