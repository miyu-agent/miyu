//! 协议上的 `model.list`（`internal/blueprint/models.md`「协议」，施工 8-7）：配好的供应商，每家的 key、对上了目录里的哪一家、
//! 模型，每个模型每一格资料的值和来源、状态（思考强度的那一格多 `key`，施工 8-18（补））；在用的目录。池、用途的 `vision`
//! （施工 8-8）：池写的成员和怎么分，派子代理能不能选、给模型看的说明（施工 8-8 补），两种用途各配的引用，没配的是
//! `null`。8-8 的 `tiers` 8-8 补去掉了。模型、key 的冷却（施工 8-9）照核心一份的冷却表，照这一刻说。`session.create` 的
//! `model` 怎么解析也在这里（[`record_or_none`]，施工 8-8）。`session.configure` 的参数（[`ConfigureParams`]，施工 8-10；`effort`
//! 施工 SM-1 加回来，照会话这时的模型的档位查在 `models/effort.rs`；钉的看图模型 `vision` 施工 VM-1，`models/vision.rs`）、
//! `subscribe` 回应的 `model`（[`next`]，施工 8-10；8-18 多 `effort`，从哪来是会话或者配置的哪一层，8-18（补）、SM-1）也在这里。
//! `model.call` 经一次性入口叫一次模型（`models/call.rs`，施工 8-20）。能出向量的模型多一格 `embedding`（施工 R-5 再补，照资源
//! 目录的 `models/embedding.toml` 认，[`embedding_names`]）。
//!
//! 1. 先等目录读完（核心写了 `ready` 以后才读）。
//! 2. `provider` 写了、不是配好了的：`unknown_provider`。
//! 3. `refresh` 是真的：先拉一遍这几家的模型列表（`miyu_session::refresh_list`），拉完再答，拉不到的照旧用上一份。不是的：
//!    没有列表、旧过 24 小时的几家在后台拉，这一次先照手头的答。
//! 4. 照不算项目配置的最终值答。key 的值从不交出去，只说有没有值。

pub(crate) mod approve;
mod call;
pub(crate) mod check;
pub(crate) mod context;
mod drivers;
pub(crate) mod effort;
mod entry;
pub(crate) mod line;
mod needs;
pub(crate) mod pin;
mod retire;
mod side;
pub(crate) mod vision;

pub(crate) use call::call;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_config::secret::{Reference, Secret};
use miyu_config::{Layer, Values};
use miyu_models::embedding::EmbeddingNames;
use miyu_models::pools;
use miyu_models::provider::{self, NoModel};
use miyu_models::settings::{PoolSettings, ProviderSettings, UseSettings};
use miyu_session::{ModelData, Next, REFETCH, STALE, refresh_list};

use crate::Core;
use crate::refusal::Refusal;

/// `model.list` 的参数：都可以不写，写 `null` 等于没写。
#[derive(Debug, Default, Deserialize)]
struct ListParams {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    refresh: Option<bool>,
    /// 只要这几个模型，`<供应商>/<模型>`（施工 V-6 上：终端的底栏只要现在用的那个，不用整份）。
    #[serde(default)]
    models: Option<Vec<String>>,
}

/// `session.configure` 的参数：`session` 必写，`model`、`persona`（施工 P-13）、`preset`、`effort`（施工 SM-1）、`context`（施工
/// CTX-1）、`vision`（施工 VM-1）、`compaction_line`（施工 CT-1）、`sandbox`（施工 SEC-10）至少写一样，空字当参数不对（「施工时定的」8-10）。`effort` 只收字和 `null`：施工 8-18 那种对象（`{"model":…,"level":…}`，旧头发的）读不成，
/// `bad_params`。
#[derive(Debug, Deserialize)]
pub(crate) struct ConfigureParams {
    /// 哪个会话。
    pub(crate) session: String,
    /// 换成的引用，还没解析；写 `null` 的回到跟着 `models.chat`（施工 8-10 再补）。不写的不换。
    #[serde(default, deserialize_with = "crate::personas::written")]
    model: Option<Option<String>>,
    /// 换成的人格（施工 P-13）：写 `null` 的换成无人格，不写的不换。
    #[serde(default, deserialize_with = "crate::personas::written")]
    persona: Option<Option<String>>,
    /// 换成的预设（施工 P-13）：不写的不换，写 `null` 的换成无工具（施工 P-16 下）。
    #[serde(default, deserialize_with = "crate::personas::written")]
    preset: Option<Option<String>>,
    /// 换成的思考强度（施工 SM-1，设计 51）：一档的名字，写 `null` 的回到跟着配置，不写的不换。
    #[serde(default, deserialize_with = "crate::personas::written")]
    effort: Option<Option<String>>,
    /// 换成的上下文上限（施工 CTX-1，设计 68）：token 数，写 `null` 的去掉，不写的不换。不是非负整数的读不成，`bad_params`。
    #[serde(default, deserialize_with = "crate::personas::written")]
    context: Option<Option<u64>>,
    /// 钉的看图模型（施工 VM-1），还没解析：写法同 `model`，写 `null` 的去掉、回到跟着 `models.vision`，不写的不换。
    #[serde(default, deserialize_with = "crate::personas::written")]
    vision: Option<Option<String>>,
    /// 钉的压缩触发线（施工 CT-1）：窗口的百分之几，写 `null` 的去掉、回到跟着 `compaction.line`，不写的不换。不是非负整数的
    /// 读不成，`bad_params`；范围由 `models/line.rs` 查。
    #[serde(default, deserialize_with = "crate::personas::written")]
    compaction_line: Option<Option<u64>>,
    /// 场所会话的沙盒开关（施工 SEC-10，`venues/sandbox.rs`）：`false` 是关掉，`true` 是开回来，不写的不换。只有接这个场所平台
    /// 的桥写得了；不是布尔的读不成，`bad_params`。
    #[serde(default)]
    sandbox: Option<bool>,
}

impl ConfigureParams {
    /// 换成的引用，原样：外层没有的是不换，写 `null` 的是里面没有（回到跟着 `models.chat`）。八样一样都没写、写了空字的
    /// 是参数不对。
    ///
    /// # Errors
    ///
    /// 八样都没写、空字：`bad_params`。
    pub(crate) fn model(&self) -> Result<Option<Option<&str>>, Refusal> {
        let empty = |text: &Option<String>| text.as_deref() == Some("");
        let none = self.model.is_none() && self.persona.is_none() && self.preset.is_none();
        let none = none && self.effort.is_none() && self.vision.is_none() && self.sandbox.is_none();
        if (none && self.context.is_none() && self.compaction_line.is_none())
            || self.effort.as_ref().is_some_and(empty)
            || self.vision.as_ref().is_some_and(empty)
            || self.model.as_ref().is_some_and(empty)
            || self.persona.as_ref().is_some_and(empty)
            || self.preset.as_ref().is_some_and(empty)
        {
            return Err(Refusal::BAD_PARAMS);
        }
        Ok(self.model.as_ref().map(Option::as_deref))
    }

    /// 换成的思考强度（施工 SM-1）：外层没有的是不换，写 `null` 的是里面没有（回到跟着配置）。同 [`ConfigureParams::model`]
    /// 先查过。
    pub(crate) fn effort(&self) -> Option<Option<&str>> {
        self.effort.as_ref().map(Option::as_deref)
    }

    /// 换成的上下文上限（施工 CTX-1）：外层没有的是不换，写 `null` 的是里面没有（去掉）。太小的由 `models/context.rs` 查。
    pub(crate) fn context(&self) -> Option<Option<u64>> {
        self.context
    }

    /// 钉的看图模型（施工 VM-1）：外层没有的是不换，写 `null` 的是里面没有（去掉）。同 [`ConfigureParams::model`] 先查过。
    pub(crate) fn vision(&self) -> Option<Option<&str>> {
        self.vision.as_ref().map(Option::as_deref)
    }

    /// 钉的压缩触发线（施工 CT-1）：外层没有的是不换，写 `null` 的是里面没有（去掉）。范围由 `models/line.rs` 查。
    pub(crate) fn compaction_line(&self) -> Option<Option<u64>> {
        self.compaction_line
    }

    /// 场所会话的沙盒开关（施工 SEC-10）：没有的是不换。谁能写由 `venues/sandbox.rs` 查。
    pub(crate) fn sandbox(&self) -> Option<bool> {
        self.sandbox
    }

    /// 换成的人格、预设（施工 P-13）：同 [`ConfigureParams::model`] 先查过。
    pub(crate) fn recast(&self) -> (Option<Option<&str>>, Option<&str>) {
        (
            self.persona.as_ref().map(Option::as_deref),
            // 无工具的照内核的写法是空的编号（施工 P-16 下）。
            self.preset
                .as_ref()
                .map(|preset| preset.as_deref().unwrap_or_default()),
        )
    }
}

/// 答 `model.list` 要的那一刻的配置：最终值、各层的文件、引用到的 key 有没有值（拿着配置服务的锁抄一份，抄完就放开）。
pub(crate) struct Snapshot {
    pub(crate) resolved: miyu_config::merge::Resolved,
    pub(crate) files: Vec<(Layer, String)>,
    pub(crate) secrets: Vec<(Reference, Option<Secret>)>,
}

impl Snapshot {
    /// 这一层的文件写成什么（数据根里的相对路径）。
    pub(crate) fn file(&self, layer: Layer) -> String {
        self.files
            .iter()
            .find(|(at, _)| *at == layer)
            .map_or_else(String::new, |(_, file)| file.clone())
    }

    /// 引用 `reference` 的值。
    pub(crate) fn secret(&self, reference: &Reference) -> Option<Secret> {
        self.secrets
            .iter()
            .find(|(at, _)| at == reference)
            .and_then(|(_, secret)| secret.clone())
    }
}

/// `model.list`：照这个连接的人那一份配置列（施工 Y-2 下下中中）。
pub(crate) async fn list(core: &Core, language: &str, params: Value) -> Result<Value, Refusal> {
    let params: ListParams = match params {
        Value::Null => ListParams::default(),
        params => serde_json::from_value(params).map_err(|_| Refusal::BAD_PARAMS)?,
    };
    let data = Arc::clone(&core.model_data);
    data.wait().await;
    // 打开模型列表算用得到目录（施工 LW-39）：旧过 `every` 的在后台取，这一次照手里的答；手里一份都没有的等这一次取完。
    // 点了刷新的（带 `refresh`，施工 LW-39 补）不看 `every` 取一次，等取完再答，取不到、等超了照手里的答。
    let want = match params.refresh {
        Some(true) => miyu_session::CatalogWant::Now,
        _ => miyu_session::CatalogWant::Fresh,
    };
    data.want_catalog_now(want, miyu_session::FIRST_CATALOG_WAIT)
        .await;
    let snapshot = snapshot(core);
    let values = snapshot.resolved.values();
    let configured = miyu_config::key::names(values.keys(), "providers.<id>", &[]);
    let mut chosen: Vec<String> = match &params.provider {
        Some(id) if !configured.contains(id) => return Err(Refusal::UNKNOWN_PROVIDER),
        Some(id) => vec![id.clone()],
        None => configured,
    };
    let only = params.models.as_deref().map(wanted).transpose()?;
    if let Some(only) = &only {
        chosen.retain(|id| only.contains_key(id));
    }
    let secret = |reference: &Reference| snapshot.secret(reference);
    if params.refresh == Some(true) {
        for id in &chosen {
            // 拉不到的已经记过一行 `WARN`，照旧用上一份。
            refresh_list(&data, &values, &secret, id)
                .await
                .unwrap_or(());
        }
    }
    let now = crate::sessions::now();
    let names = embedding_names(core);
    let whole = only.is_none();
    // 要列那一家目录里的全部模型：照记下的答（施工 V-32：不常驻时读 `listing.json`，没记过的临时读整份目录补），要读盘，在
    // 阻塞线程里。
    let snapshot = Arc::new(snapshot);
    let listed = {
        let (data, snapshot, chosen) = (Arc::clone(&data), Arc::clone(&snapshot), chosen.clone());
        tokio::task::spawn_blocking(move || {
            data.listing(&chosen, |knowledge, id| {
                let models = only.as_ref().and_then(|only| only.get(id));
                entry::provider(&data, knowledge, &snapshot, id, now, &names, models)
            })
        })
        .await
        .map_err(|error| {
            tracing::error!(target: "miyu::endpoint", panic = error.is_panic(), "model list panicked");
            Refusal::INTERNAL
        })?
    };
    let mut providers = listed.answers;
    // 这一家真要哪几项、是不是软件包带的（施工 FX-11）：头照它只画真有的项。
    needs::stamp(&mut providers, &snapshot.resolved, &core.system_packages());
    let catalog = listed.catalog.map_or(
        Value::Null,
        |(source, fetched)| json!({"source": source.as_str(), "fetched": fetched}),
    );
    // 不写 refresh 的：答好了再在后台拉，这一次照手头的（拉得快的时候也不会抢在答之前换上，mac 的 CI 上碰到过）。
    if params.refresh != Some(true) {
        refresh_stale(&data, &snapshot, &chosen, whole);
    }
    let uses = UseSettings::from(&values);
    Ok(json!({
        "providers": providers,
        "pools": pools_json(&values),
        "side": side::listed(core, &values, (&crate::config::methods::words(core, language)?, language)),
        "uses": {"chat": uses.chat, "vision": uses.vision},
        "catalog": catalog,
    }))
}

/// `models` 照供应商分好：`<供应商>/<模型>`，第一个 `/` 前面是供应商（模型名里可以再有 `/`）。没有 `/`、两边有空的：
/// `bad_params`。
fn wanted(models: &[String]) -> Result<BTreeMap<String, BTreeSet<String>>, Refusal> {
    let mut wanted: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for reference in models {
        match reference.split_once('/') {
            Some((provider, model)) if !provider.is_empty() && !model.is_empty() => {
                wanted
                    .entry(provider.to_string())
                    .or_default()
                    .insert(model.to_string());
            }
            _ => return Err(Refusal::BAD_PARAMS),
        }
    }
    Ok(wanted)
}

/// 认能出向量的模型的规矩（施工 R-5 再补）：每次照资源目录的 `models/embedding.toml` 读。读不了、写错了的这一次一个都不标，
/// 记一行 `WARN`，`model.list` 照常答。
fn embedding_names(core: &Core) -> EmbeddingNames {
    let read = core
        .resources
        .embedding_names()
        .map_err(|error| error.to_string())
        .and_then(|text| EmbeddingNames::parse(&text));
    read.unwrap_or_else(|error| {
        tracing::warn!(target: "miyu::endpoint", error = error.as_str(), "embedding names unreadable");
        EmbeddingNames::default()
    })
}

/// 每个池：名字、怎么分（没写的照成员定）、写的成员（照写的原样），派子代理能不能选（没写的是 `false`，三个固定池是 `true`）、
/// 给模型看的说明（没写的是 `null`，施工 8-8 补）、是不是三个固定池之一（`fixed`，施工 Q-1：头照它不给删、不给改名）。照名字排。
fn pools_json(values: &Values) -> Vec<Value> {
    pools::names(values)
        .into_iter()
        .filter_map(|name| {
            let (models, strategy) = pools::listed(values, &name)?;
            let settings = PoolSettings::at(values, &[&name]);
            // 删空了的池留着（施工 8-23：下架的模型移出池），标成用不了。
            let usable = !models.is_empty();
            Some(json!({
                "name": name,
                "strategy": strategy.as_str(),
                "models": models,
                "usable": usable,
                "subagent": settings.subagent,
                "description": settings.description,
                "fixed": pools::FIXED.contains(&name.as_str()),
            }))
        })
        .collect()
}

/// `subscribe` 回应的 `model`（施工 8-10）：`{"ref":…,"endpoint":…,"model":…}`，会话接下来请求的；轮换的池没有 `endpoint`、
/// `model`，一个模型都没有的没有这一格。施工 8-18 多 `effort`：`{"level":…,"from":…}`，接下来那个模型真用的思考强度，什么
/// 都不带的没有。
pub(crate) fn next(next: &Next) -> Option<Value> {
    if next.is_empty() {
        return None;
    }
    let mut written = serde_json::Map::new();
    if let Some(reference) = &next.reference {
        written.insert("ref".to_string(), json!(reference));
    }
    if let Some(model) = &next.model {
        written.insert("endpoint".to_string(), json!(model.endpoint.as_str()));
        written.insert("model".to_string(), json!(model.model.as_str()));
    }
    if let Some(effort) = &next.effort {
        written.insert(
            "effort".to_string(),
            json!({"level": effort.level, "from": effort.from.as_str()}),
        );
    }
    Some(Value::Object(written))
}

/// `session.create`、`session.configure` 的 `model`（施工 8-8）、`vision`（施工 VM-1）：照这时的配置查过，交回会话记下的引用
/// （模型或 `@池`）。照不算项目配置的最终值：模型这一块项目配置里本来就不能写。写的是一个空的固定池时当成没写（施工
/// SIDE-1、SIDE-2，设计 43 第三节第 3 条，2026-11-20 项目主人定），交回没有，记一行 `INFO empty pool fallback`。
///
/// # Errors
///
/// 解析不出：写法不对（连同以前的挡位名）、没有这家供应商、没有这个池、人自己建的池是空的（`unknown_model`，原话记一行
/// `DEBUG`）。
pub(crate) fn record_or_none(core: &Core, text: &str) -> Result<Option<String>, Refusal> {
    let values = core.config().resolved().values();
    if let Some(pool) = miyu_models::reference::empty_fixed_pool(&values, text) {
        tracing::info!(target: "miyu::endpoint", pool, "empty pool fallback");
        return Ok(None);
    }
    miyu_models::reference::record(&values, text)
        .map(Some)
        .map_err(|NoModel(why)| {
            tracing::debug!(target: "miyu::endpoint", why = %why, "unknown model");
            Refusal::UNKNOWN_MODEL
        })
}

/// 抄一份这一刻的配置：每个用得到的引用（key，和地址是环境变量的引用时，施工 8-6b）都先取好值，拉列表、`model.list`
/// 用的是同一份，不会各自再问一次核心的环境。`provider.detect`、`provider.test` 也用（施工 8-11）。
pub(crate) fn snapshot(core: &Core) -> Snapshot {
    // 照这个人那一份（施工 Y-2 下下中中）：他的供应商、他用得上的两份密钥。
    let config = core.config();
    let resolved = config.resolved().clone();
    let values = resolved.values();
    let files = [Layer::System]
        .into_iter()
        .map(|layer| (layer, config.file().shown.clone()))
        .collect();
    let secrets = miyu_config::key::names(values.keys(), "providers.<id>", &[])
        .iter()
        .flat_map(|id| {
            let settings = ProviderSettings::at(&values, &[id]);
            let base_url = match settings.base_url {
                Some(miyu_config::Address::Env(name)) => Some(Reference::Env(name)),
                _ => None,
            };
            settings.key.into_iter().chain(base_url)
        })
        .map(|reference| {
            let secret = config.secret(&reference);
            (reference, secret)
        })
        .collect();
    Snapshot {
        resolved,
        files,
        secrets,
    }
}

/// 在后台拉这几家的列表，这一次不等：列整份的（`whole`，配置页、选模型的框）每家最多 [`REFETCH`] 拉一次（施工 V-26：上游换了
/// 模型，开一次菜单就跟上）；只要几个模型的（底栏）照旧只拉没有列表、旧过 [`STALE`] 的，聊天时不一直去打供应商。这一家
/// 自己用不了的不拉（拉了也是白拉，每问一次记一行）。拉到的变了，订着配置流的连接收到 `models.changed`。
fn refresh_stale(data: &Arc<ModelData>, snapshot: &Snapshot, chosen: &[String], whole: bool) {
    let values = snapshot.resolved.values();
    let now = miyu_kernel::time::Timestamp::from_unix_millis(now_millis());
    for id in chosen {
        let usable = data.with(|knowledge| provider::provider(&values, knowledge, id).is_ok());
        if !usable {
            continue;
        }
        let due = match whole {
            true => data.claim_list(id, REFETCH),
            false => !data
                .list_fetched(id)
                .zip(now)
                .is_some_and(|(fetched, now)| {
                    let age = now.unix_millis().saturating_sub(fetched.unix_millis());
                    u128::try_from(age).is_ok_and(|age| age < STALE.as_millis())
                }),
        };
        if !due {
            continue;
        }
        let (data, id) = (Arc::clone(data), id.clone());
        let values = values.clone();
        let secrets = snapshot.secrets.clone();
        tokio::spawn(async move {
            let secret = |reference: &Reference| {
                secrets
                    .iter()
                    .find(|(at, _)| at == reference)
                    .and_then(|(_, secret)| secret.clone())
            };
            // 拉不到的已经记过一行 `WARN`。
            refresh_list(&data, &values, &secret, &id)
                .await
                .unwrap_or(());
        });
    }
}

/// 此刻，Unix 毫秒。
fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// 空的模型资料：没有档案、没有目录，读完了（核心起来时先用它，`Core::with_model_data` 换上真的；施工 K-1 上从 `lib.rs`
/// 挪过来）。
pub(crate) fn empty_data() -> Arc<ModelData> {
    let data = ModelData::new(
        miyu_models::profile::Profiles::default(),
        miyu_models::matching::Vendors::default(),
        None,
    );
    data.loaded(None, miyu_session::Observed::default());
    Arc::new(data)
}
