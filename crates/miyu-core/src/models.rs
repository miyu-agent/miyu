//! 模型（`internal/blueprint/models.md`、`core.md`「模型」，施工 8-6、8-7）：起来时读资源目录里的供应商档案
//! （`models/profiles.toml`）、认原厂的表（`models/vendors.toml`），造每个会话的路由（`miyu_session::Routes`）和核心一份的
//! 模型资料（`miyu_session::ModelData`）。写了 `ready` 以后在阻塞线程里读目录（[`catalog`]）、用出来的、供应商的列表，
//! 读完放行等着它的；再在后台更新目录（[`refresh`]）。另造一个不走代理的 GET 客户端给第一次接入探本机的服务（施工
//! 8-11），POST 的客户端也配一个不走代理的（施工 8-11 补：地址落在本机的平时发请求也不该被代理挡住）。用哪家供应商、
//! 哪个模型、哪个 key，全照配置。冷却的规矩照配置当场换
//! （[`follow_cooldown`]，施工 8-9）。
//!
//! 档案、认原厂的表是 TOML，这里读成 JSON 交给 `miyu-models`（那一层只用白名单里的 `serde_json`）。

pub mod catalog;
pub(crate) mod digest;
pub mod logos;
pub mod recall;
pub mod refresh;

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::{mpsc, watch};

use miyu_config::merge::Resolved;
use miyu_config::secret::Reference;
use miyu_http::{Proxy, client, fetcher};
use miyu_models::catalog::Recalled;
use miyu_models::cooldown::Rules;
use miyu_models::matching::Vendors;
use miyu_models::profile::Profiles;
use miyu_models::settings::CatalogSettings;
use miyu_session::{
    CatalogWant, IDLE, ModelData, ModelDirs, Models, Observed, Routes, read_observed,
};
use miyu_store::resources::ResourceRoot;

use crate::TARGET;
use recall::{Read, Version};
use refresh::{Refresher, Schedule};

/// 照资源目录造路由，模型资料还没读（目录、用出来的、供应商的列表随 [`begin`]、[`follow`]）。用出来的、列表写进 `state`
/// （[`ModelDirs`] 那两处，没有的不写）。
///
/// # Errors
///
/// 档案、认原厂的表读不出来、写法不对（安装坏了）；HTTP 客户端造不出来（系统的证书读不了之类）。交回原因。
pub fn prepare(resources: &ResourceRoot, state: Option<ModelDirs>) -> Result<Routes, String> {
    let profiles = resources
        .profiles()
        .map_err(|error| error.to_string())
        .and_then(|text| profiles(&text))?;
    let vendors = resources
        .vendors()
        .map_err(|error| error.to_string())
        .and_then(|text| vendors(&text))?;
    let placeholder_tool = resources
        .placeholder_tool()
        .map_err(|error| error.to_string())?;
    tracing::info!(
        target: TARGET,
        profiles = profiles.providers.len(),
        "model profiles loaded"
    );
    // 地址落在本机的不走代理（施工 8-11 补）：环境变量里的代理不会自动绕过回环。
    let direct = client(Proxy::Off).map_err(|error| error.to_string())?;
    let client = client(Proxy::FromEnvironment).map_err(|error| error.to_string())?;
    let lists = fetcher(Proxy::FromEnvironment).map_err(|error| error.to_string())?;
    // 探本机的服务不走代理（施工 8-11）：同上。
    let local = fetcher(Proxy::Off).map_err(|error| error.to_string())?;
    let data = ModelData::new(profiles, vendors, state)
        .with_placeholder_tool(placeholder_tool)
        .with_fetcher(lists)
        .with_local(local);
    Ok(Routes {
        client,
        direct,
        data: Arc::new(data),
        idle: IDLE,
    })
}

/// 照资源目录造路由，没有目录（不看缓存、不后台更新、不写 `state`；施工 LW-39 起安装包不带目录）：测试、进程内的头用。
///
/// # Errors
///
/// 同 [`prepare`]。
pub fn routes(resources: &ResourceRoot) -> Result<Arc<dyn Models>, String> {
    let routes = prepare(resources, None)?;
    routes.data.loaded(None, Observed::default());
    Ok(Arc::new(routes))
}

/// 最早的一步（施工 V-2 下补）：一起来就在一个线程里读缓存目录 `cache`（`<缓存目录>/models`）里后台拉的目录，和读配置、生成
/// 文件这些起来的步子并着走。头一连上就要载入会话，载入要等目录读完。线程起不来的，到 [`begin`] 再读。`models` 是资源目录的
/// `models/`（认原厂的表、图标表在里面），`program` 是程序的真实位置：两样一起算记下的那份的版本串（[`recall::Version`]）。
/// `state` 是路由写东西的两处 [`ModelDirs`]：拉到的那一处记下的那份对得上缓存里那一份的，不读整份目录（施工 V-25 下，[`recall`]）。
pub fn read_early(
    models: PathBuf,
    cache: Option<PathBuf>,
    program: Option<PathBuf>,
    state: Option<ModelDirs>,
) -> Early {
    let version = Version::of_places(&models, program.as_deref());
    let (reading, versioned, at) = (
        cache.clone(),
        version.clone(),
        state.as_ref().map(|dirs| dirs.cache.clone()),
    );
    // 记着还在读（施工 TMP-3）：测试的夹具照它等读完再删临时目录（`settled`）。核心走的时候不等它，关了门它读完也不再起写盘的
    // 线程（施工 CS-8，`pending.rs`）。
    let held = crate::pending::working();
    let thread = std::thread::Builder::new()
        .name("catalog".to_string())
        .spawn(move || {
            let read = recall::early(reading.as_deref(), versioned.as_ref(), at.as_deref());
            drop(held);
            read
        });
    if let Err(error) = &thread {
        tracing::warn!(target: TARGET, error = %error, "catalog thread not started");
    }
    Early {
        models,
        cache,
        version,
        state,
        thread: thread.ok(),
    }
}

/// [`read_early`] 起的那一次读。
pub struct Early {
    /// 资源目录的 `models/`：图标表在里面。
    models: PathBuf,
    /// 缓存目录（`<缓存目录>/models`）；算不出来的没有。
    cache: Option<PathBuf>,
    /// 算版本串要的（施工 V-25 下）；没有的照旧常驻。
    version: Option<Version>,
    /// 路由写东西的两处：记下的那份在拉到的那一处（[`ModelDirs::cache`]）。
    state: Option<ModelDirs>,
    thread: Option<std::thread::JoinHandle<Read>>,
}

impl Early {
    /// 缓存目录（`<缓存目录>/models`）：写了 `ready` 以后照它在后台更新（[`follow`]）。算不出来的没有。
    pub fn cache(&self) -> Option<PathBuf> {
        self.cache.clone()
    }

    /// 等它读完；线程没起来的现在读，读的线程 panic 了的当没读到。在阻塞线程里调。
    fn finish(&mut self) -> Read {
        let Some(thread) = self.thread.take() else {
            let _held = crate::pending::working();
            let state = self.state.as_ref().map(|dirs| dirs.cache.as_path());
            return recall::early(self.cache.as_deref(), self.version.as_ref(), state);
        };
        thread.join().unwrap_or_else(|_| {
            tracing::error!(target: TARGET, "catalog read panicked");
            Read::Full(None, None)
        })
    }
}

/// 路由写东西的两处（施工 FH-2）：用出来的、拉到的，位置照数据根的方法。
pub(crate) fn dirs(root: &miyu_store::root::DataRoot) -> ModelDirs {
    ModelDirs {
        state: root.model_state(),
        cache: root.model_cache(),
    }
}

/// 等后台读目录的、写整理好的那一份的线程都做完（施工 FL-13）：只有测试用（`testkit` 特性）。测试的夹具删临时目录之前调：
/// 改存以前的原文的线程（`digest.rs`）是读完目录才起的，[`ModelData::wait`] 等到的时候它可能还没写；夹具先删了目录，它会
/// 把目录一层层建回来、留在临时目录里。核心自己放锁之前只关门、等已经起了的写完，不等还在读的（`pending.rs`，施工 CS-8）。会阻塞到
/// 都做完。
#[cfg(any(test, feature = "testkit"))]
pub fn settled() {
    crate::pending::finish();
}

/// 造好路由以后（施工 V-2 下）：在阻塞线程里等 [`read_early`] 的目录、读用出来的，读完放行要它的（造会话、载入、
/// `model.list`）。不等写 `ready`。交回读好的图标表，[`follow`] 照它在后台拉图标。
///
/// 目录不常驻（施工 V-25 下）：记下的那份对上了的直接换上；读了整份目录、又算得出版本串的，照起来时的配置 `config` 把写过
/// 的都查一遍记下、写盘（`INFO catalog recall built`），`model.list` 记下的那份（`listing.json`）照它重算（施工 V-32），再放掉
/// 整份目录、把空着的堆还给系统。没有缓存目录、不知道程序在哪的照旧常驻。
pub fn begin(
    data: Arc<ModelData>,
    early: Early,
    state: Option<ModelDirs>,
    config: Option<Resolved>,
) -> Reading {
    let table = early.models.join(logos::TABLE);
    let reading = Arc::clone(&data);
    let version = early.version.clone();
    let task = tokio::task::spawn_blocking(move || {
        let mut early = early;
        let observed = state.as_ref().map(read_observed).unwrap_or_default();
        let reader = early
            .version
            .clone()
            .zip(early.cache.clone())
            .map(|(version, cache)| recall::reader(cache, version));
        match (early.finish(), reader, config.as_ref()) {
            (Read::Recalled(recalled), Some(reader), _) => {
                reading.recalled(recalled, observed, reader);
            }
            (Read::Full(Some(loaded), Some(of)), Some(reader), Some(config)) => {
                let started = std::time::Instant::now();
                let empty = Recalled::new(&of, loaded.source, &loaded.fetched);
                let recalled = reading.fill(empty, &loaded, config);
                let (providers, models) = recalled.len();
                tracing::info!(
                    target: TARGET,
                    source = loaded.source.as_str(),
                    fetched = loaded.fetched.as_str(),
                    providers,
                    models,
                    ms = started.elapsed().as_millis(),
                    "catalog recall built"
                );
                // `model.list` 记下的那份照新目录重算（施工 V-32）：头连上来列整份时不用再读一次整份目录。
                reading.relist(&loaded, &of);
                drop(loaded);
                reading.recalled(recalled, observed, reader);
            }
            // 没拉过目录（施工 LW-39）：空的，留着临时读的办法，拉到第一份以后照重启以后的样子不常驻。
            (Read::Full(None, _), Some(reader), _) => reading.not_fetched(observed, reader),
            (Read::Full(loaded, _), _, _) => reading.loaded(loaded, observed),
            (Read::Recalled(_), None, _) => {
                // 记下的那份对上了却没有读法（不会发生：两样都照 `version` 来）：当没读到。
                reading.loaded(None, observed);
            }
        }
        // 配置里写的、目录里查不到的（施工 LW-39）：交给 [`follow`] 补取一次。都记下了的只照记下的问，不读目录。
        let missing = config
            .as_ref()
            .map(|config| reading.remember_configured(config))
            .unwrap_or_default();
        // 读目录剩下的还给系统（23 F3，施工 V-2 再补）：原文、解析的半成品、不常驻时整份目录都放掉了，glibc 不还就一直占着。
        miyu_heap::trim();
        (logos::table(&table), missing)
    });
    Reading {
        data,
        task,
        version,
    }
}

/// [`begin`] 起的那一次读。
pub struct Reading {
    data: Arc<ModelData>,
    /// 读好的图标表，配置里写的、目录里查不到的（施工 LW-39）。
    task: tokio::task::JoinHandle<(Option<miyu_models::logos::LogoTable>, Vec<String>)>,
    /// 算版本串要的：后台更新换新目录时照它算（施工 V-25 下）。
    version: Option<Version>,
}

/// 写了 `ready` 以后：等读完，再照 `settings` 在后台拉图标、等着要目录的时候取（施工 LW-39：只在用得到的时候取，
/// [`refresh`]）。缓存目录 `cache`（`<缓存目录>/models`）算不出来的没有目录、不拉。要目录的口子（`ModelData::
/// on_catalog_wanted`）当场装上：读完以前打开模型列表的也记着；读完以后配置里写的模型查不到的，补取一次。
pub fn follow(reading: Reading, cache: Option<PathBuf>, settings: watch::Receiver<Schedule>) {
    let (wanted, wants) = mpsc::unbounded_channel();
    if cache.is_some() {
        let sender = wanted.clone();
        reading.data.on_catalog_wanted(Arc::new(move |want| {
            // 后台更新停了（核心在走）的收不到，无妨。
            drop(sender.send(want));
        }));
    }
    tokio::spawn(async move {
        let Reading {
            data,
            task,
            version,
        } = reading;
        let (table, missing) = match task.await {
            Ok(read) => read,
            Err(error) => {
                tracing::error!(target: TARGET, panic = error.is_panic(), "catalog read panicked");
                data.loaded(None, Observed::default());
                (None, Vec::new())
            }
        };
        // 缓存目录算不出来的不拉：算的时候已经记过一行 `WARN catalog cache unavailable`（[`cache`]）。
        let Some(cache) = cache else {
            return;
        };
        if !missing.is_empty() {
            drop(wanted.send(CatalogWant::Missing(missing)));
        }
        drop(wanted);
        // 和拉供应商的列表用同一个 GET 的客户端（[`prepare`] 造的）。
        if let Some(client) = data.fetcher().cloned() {
            // 供应商的图标（施工 8-31）：和目录一个节奏，另一个任务。
            if let Some(table) = table {
                tokio::spawn(
                    logos::Logos {
                        data: Arc::clone(&data),
                        client: client.clone(),
                        dir: cache.join("logos"),
                        table,
                    }
                    .run(settings.clone()),
                );
            }
            Refresher {
                data,
                client,
                cache,
                version,
            }
            .run(settings, wants)
            .await;
        }
    });
}

/// 缓存目录里放目录的地方：`<缓存目录>/models`（`store.md` 第 3 条，整台机器共用）。算不出来的记一行，交回空的。
pub fn cache(env: &miyu_store::env::Env) -> Option<PathBuf> {
    match miyu_store::root::cache_root(env) {
        Ok(root) => Some(root.join("models")),
        Err(error) => {
            tracing::warn!(target: TARGET, reason = crate::sandbox::why(&error), "catalog cache unavailable");
            None
        }
    }
}

/// 配置里 `[models.catalog]` 那几项：配置换了当场跟着换（当场生效）。地址是环境变量的引用的照核心的环境取（施工 8-8）。
pub fn catalog_settings(
    mut config: watch::Receiver<Arc<miyu_endpoint::config::Config>>,
) -> watch::Receiver<Schedule> {
    let of = |config: &miyu_endpoint::config::Config| {
        let settings = CatalogSettings::from(&config.resolved().values());
        Schedule::of(settings, &|name| {
            let secret = config.secret(&Reference::Env(name.to_string()))?;
            Some(secret.expose().to_string())
        })
    };
    let (sender, receiver) = watch::channel(of(&config.borrow_and_update()));
    tokio::spawn(async move {
        while config.changed().await.is_ok() {
            let now = of(&config.borrow_and_update());
            sender.send_if_modified(|old| {
                let changed = *old != now;
                *old = now;
                changed
            });
        }
    });
    receiver
}

/// 配置里 `[models.cooldown]` 那三类（施工 8-9，`models.md`「对外的样子」）：当场生效，起来时照配置换上，配置换了跟着换，
/// 下一次出错用新的。冷却表本身在模型资料里，只在内存里。
pub fn follow_cooldown(
    mut config: watch::Receiver<Arc<miyu_endpoint::config::Config>>,
    data: Arc<ModelData>,
) {
    let rules =
        |config: &miyu_endpoint::config::Config| Rules::from_values(&config.resolved().values());
    data.set_cooldown_rules(rules(&config.borrow_and_update()));
    tokio::spawn(async move {
        while config.changed().await.is_ok() {
            let now = rules(&config.borrow_and_update());
            data.set_cooldown_rules(now);
        }
    });
}

/// 配置换了（施工 V-25 下）：目录不常驻时，在阻塞线程里把配置里新写的模型照整份目录查一遍记下（`ModelData::
/// remember_configured`），路由下一轮问到时不用在 tokio 的线程上读目录。常驻的什么都不做。
pub fn follow_recall(
    mut config: watch::Receiver<Arc<miyu_endpoint::config::Config>>,
    data: Arc<ModelData>,
) {
    tokio::spawn(async move {
        while config.changed().await.is_ok() {
            let resolved = config.borrow_and_update().resolved().clone();
            let data = Arc::clone(&data);
            let asking = Arc::clone(&data);
            let remembered =
                tokio::task::spawn_blocking(move || asking.remember_configured(&resolved)).await;
            match remembered {
                // 新写的模型目录里查不到的，补取一次（施工 LW-39）。
                Ok(missing) if !missing.is_empty() => {
                    data.want_catalog(CatalogWant::Missing(missing));
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::error!(target: TARGET, panic = error.is_panic(), "catalog recall panicked");
                }
            }
        }
    });
}

/// 认原厂的表：TOML 的字先变成 JSON，再照 `miyu-models` 的样子读。
///
/// # Errors
///
/// TOML 写法不对、形状不对：原因写明是这张表。
pub fn vendors(text: &str) -> Result<Vendors, String> {
    let document = toml_edit::Document::parse(text).map_err(|error| {
        format!(
            "models/vendors.toml not readable: {}",
            error.message().trim()
        )
    })?;
    Vendors::parse(&table(document.as_table())?)
}

/// 读档案：TOML 的字先变成 JSON，再照 `miyu-models` 的样子读。
///
/// # Errors
///
/// TOML 写法不对、有 JSON 写不下的值（日期时间）、形状不对：原因写明是档案。
pub fn profiles(text: &str) -> Result<Profiles, String> {
    let document = toml_edit::Document::parse(text).map_err(|error| {
        format!(
            "models/profiles.toml not readable: {}",
            error.message().trim()
        )
    })?;
    let json = table(document.as_table())?;
    Profiles::parse(&json)
}

/// 一张 TOML 的表（有表头的、行内的都行）写成 JSON 的对象。
fn table(table: &dyn toml_edit::TableLike) -> Result<serde_json::Value, String> {
    let mut object = serde_json::Map::new();
    for (key, node) in table.iter() {
        let value = match node {
            toml_edit::Item::Value(value) => value_json(value)?,
            toml_edit::Item::Table(inner) => self::table(inner)?,
            toml_edit::Item::ArrayOfTables(array) => serde_json::Value::Array(
                array
                    .iter()
                    .map(|inner| self::table(inner))
                    .collect::<Result<_, _>>()?,
            ),
            toml_edit::Item::None => continue,
        };
        object.insert(key.to_string(), value);
    }
    Ok(serde_json::Value::Object(object))
}

/// 一个 TOML 的值写成 JSON。
fn value_json(value: &toml_edit::Value) -> Result<serde_json::Value, String> {
    Ok(match value {
        toml_edit::Value::String(text) => serde_json::Value::from(text.value().as_str()),
        toml_edit::Value::Integer(number) => serde_json::Value::from(*number.value()),
        toml_edit::Value::Float(number) => serde_json::Value::from(*number.value()),
        toml_edit::Value::Boolean(on) => serde_json::Value::from(*on.value()),
        toml_edit::Value::Array(array) => {
            serde_json::Value::Array(array.iter().map(value_json).collect::<Result<_, _>>()?)
        }
        toml_edit::Value::InlineTable(inner) => table(inner)?,
        toml_edit::Value::Datetime(_) => {
            return Err("models/profiles.toml not readable: a date is not expected".to_string());
        }
    })
}

#[cfg(test)]
mod tests;
