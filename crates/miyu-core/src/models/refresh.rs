//! 后台更新目录（`internal/blueprint/models.md`「怎么走」第二条第 3 条，施工 8-7）：`models.catalog.update` 开着的，GET
//! `url`，带上次的 `ETag`，连接 10 秒、整个 60 秒、最多 32 MiB。
//!
//! - 只在用得到的时候取（施工 LW-39，照 LiteMiyu2 帮手一百一十八第三步）：核心起来、平时说话都不因为目录旧了去取。用得到的
//!   地方经 `miyu_session::ModelData::want_catalog` 说一声（[`due`] 判取不取）：打开模型列表、走供应商设置和第一次接入的，
//!   缓存旧过 `every`（缓存里没有读得了的一份的当最旧）才取；配置里写的模型在目录里查不到的（认不出的本机的服务
//!   不算，施工 LW-39 补），这一批没为它取过才补取一次（取过的记在 `meta` 的 `missing`，重启也照它，同一批不再取）；
//!   人点了刷新的（`model.list` 带 `refresh`，施工 LW-39 补）不看 `every`，上次取到不到一分钟的不取。
//! - 请求压缩（施工 LW-39，`miyu_http::get_streamed`）：回 `gzip` 的边收边解，正文一块块交给阻塞线程边读边抽出用得上的
//!   格，整份原文不进内存（压缩的、解开的各数 32 MiB 的上限）。
//! - 200：至少有一家供应商才算好的；缓存目录里只写整理好的一份（[`super::catalog::compact`]，临时文件再改名，`meta` 一起），
//!   不留原文，以前的程序留下的原文、快照整理好的那一份（施工 LW-39 起不带快照）、别的写法版本的一并删掉；换上新的，记
//!   `INFO catalog refreshed`。目录不常驻的（施工 V-25 下）：照新目录把记下的键全部重算、原子地换上、写盘，新目录随后放掉。304：只改 `meta` 的 `fetched`，记 `INFO catalog not modified`。
//! - 别的、读不了的、写不进的：记 `WARN catalog refresh failed`；要新的一小时内、补取和点了刷新的五分钟内不再试。
//! - 配置改了（当场生效）照新的算。缓存目录算不出来的不拉。
//! - `url` 可以是环境变量的引用（施工 8-8，[`Schedule`]）：照核心的环境取，没设、设成空的到点了照失败算，记一行 `WARN`。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{mpsc, watch};

use miyu_config::Address;
use miyu_http::{Client, Get, Streamed, get_streamed};
use miyu_kernel::time::Timestamp;
use miyu_models::catalog::{Catalog, CatalogSource, Loaded};
use miyu_models::settings::CatalogSettings;
use miyu_session::{CatalogWant, ModelData};

use super::catalog::{
    BODY_OF, COMPACT_PREFIX, FILE, LEFTOVER_DIGEST, META, Meta, compact, has_copy,
};
use super::recall::Version;
use crate::TARGET;

/// 要新的（[`CatalogWant::Fresh`]）失败了多久以后再试。
pub const RETRY: Duration = Duration::from_secs(60 * 60);

/// 补取（[`CatalogWant::Missing`]）失败了多久以后再试（施工 LW-39）。
pub const RETRY_MISSING: Duration = Duration::from_secs(5 * 60);

/// 人点了刷新（[`CatalogWant::Now`]，施工 LW-39 补）：上次取到（连同 304）不到这么久的不再取，防连点。
pub const AGAIN_NOW: Duration = Duration::from_secs(60);

/// 整个最多多久。
const TIMEOUT: Duration = Duration::from_secs(60);

/// 最多多少字节。
const LIMIT: usize = 32 * 1024 * 1024;

/// 后台更新要的：交给谁、用哪个客户端、缓存在哪（`<缓存目录>/models`）、新目录的版本串怎么算。
#[derive(Clone)]
pub struct Refresher {
    /// 换上新目录的地方。
    pub data: Arc<ModelData>,
    /// GET 用的客户端（`miyu_http::fetcher`）。
    pub client: Client,
    /// 缓存的目录。
    pub cache: PathBuf,
    /// 算新目录的版本串要的（施工 V-25 下，[`super::recall::Version`]）：目录不常驻时照它把记下的那份换成新的；没有的（不知道
    /// 程序在哪）照旧常驻。
    pub version: Option<Version>,
}

/// 后台更新照的：`[models.catalog]` 这一刻的最终值，地址照核心的环境取好了（施工 8-8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    /// 拉不拉。
    pub update: bool,
    /// 从哪拉：写死的照写的；是环境变量的引用的照核心的环境取，没设、设成空的是空的。
    pub url: Option<String>,
    /// 要新的时，缓存旧过这么久才拉。
    pub every: Duration,
}

impl Schedule {
    /// 照 `[models.catalog]` 的最终值 `settings`，环境变量的引用照 `env` 取（核心的环境：`config.md` 第九条第 5 条）。
    pub fn of(settings: CatalogSettings, env: &dyn Fn(&str) -> Option<String>) -> Schedule {
        let url = match settings.url {
            Address::Literal(text) => Some(text),
            Address::Env(name) => env(&name),
        };
        Schedule {
            update: settings.update,
            url: url.filter(|url| !url.is_empty()),
            every: settings.every,
        }
    }
}

/// 拉一次的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refreshed {
    /// 拿到了新的，换上了。
    Replaced,
    /// 和缓存里的一样。
    NotModified,
    /// 没成，记过一行。
    Failed,
}

/// 还要等多久再拉：`fetched` 是上次拉的时刻（没有的马上拉），`failed` 是上次失败的时刻（有的照一小时后）。供应商的图标照它
/// 定时拉（`super::logos`）；目录施工 LW-39 起只在用得到的时候取（[`due`]）。
pub fn next_try(
    now: SystemTime,
    fetched: Option<SystemTime>,
    every: Duration,
    failed: Option<SystemTime>,
) -> Duration {
    let due = match failed {
        Some(failed) => failed + RETRY,
        None => fetched.map_or(now, |fetched| fetched + every),
    };
    due.duration_since(now).unwrap_or(Duration::ZERO)
}

/// 缓存里那一份：什么时候拉的，那时照哪一批查不到的补取过（`meta` 的 `missing`）。
pub type Cached<'a> = (SystemTime, &'a [String]);

/// 为 `want` 取不取（施工 LW-39）：`copy` 是缓存里那一份（没有读得了的、时刻读不懂的没有），`failed` 是上次失败的时刻。
///
/// - 要新的：上次失败一小时内不取；没有一份的取；旧过 `every` 的取。
/// - 补取：上次失败五分钟内不取；没有一份的取；这一批里有没为它取过的取（不都在 `copy` 记的那一批里）。
/// - 点了刷新（施工 LW-39 补）：不看 `every`；上次失败五分钟内不取；上次取到不到一分钟（[`AGAIN_NOW`]）的不取。
/// - 手里一份都没有的（全新安装、一直离线，施工 LW-39 起安装包不带目录）：哪一种都照五分钟再试，联上网以后很快就取得到。
pub fn due(
    now: SystemTime,
    want: &CatalogWant,
    copy: Option<Cached<'_>>,
    every: Duration,
    failed: Option<SystemTime>,
) -> bool {
    let (retry, stale) = match want {
        CatalogWant::Fresh => (
            RETRY,
            copy.is_none_or(|(fetched, _)| fetched + every <= now),
        ),
        CatalogWant::Missing(missing) => (
            RETRY_MISSING,
            copy.is_none_or(|(_, tried)| !missing.iter().all(|model| tried.contains(model))),
        ),
        CatalogWant::Now => (
            RETRY_MISSING,
            copy.is_none_or(|(fetched, _)| fetched + AGAIN_NOW <= now),
        ),
    };
    let retry = if copy.is_none() { RETRY_MISSING } else { retry };
    stale && failed.is_none_or(|failed| failed + retry <= now)
}

impl Refresher {
    /// 一直跑：每收到一次要目录（`wants`），照 `settings`（配置改了当场换）判取不取（[`due`]），该取的取一次。`settings`、
    /// `wants` 的发送方没了就停。
    pub async fn run(
        self,
        mut settings: watch::Receiver<Schedule>,
        mut wants: mpsc::UnboundedReceiver<CatalogWant>,
    ) {
        let mut failed = None;
        // 最近一次说的「配置里写的、目录里查不到的」：取到了记进 `meta`，同一批不再为它取。
        let mut missing: Vec<String> = Vec::new();
        loop {
            let want = tokio::select! {
                want = wants.recv() => match want {
                    Some(want) => want,
                    None => return,
                },
                changed = settings.changed() => match changed {
                    Ok(()) => continue,
                    Err(_) => return,
                },
            };
            if let CatalogWant::Missing(list) = &want {
                missing.clone_from(list);
            }
            let now = settings.borrow_and_update().clone();
            if !now.update {
                self.data.catalog_want_handled();
                continue;
            }
            // 缓存里没有这个程序读得了的一份的（写法换了版本、被删了），`meta` 再新也当没拉过（施工 LW-39）。
            let meta = Meta::read(&self.cache).filter(|_| has_copy(&self.cache));
            let copy = meta
                .as_ref()
                .and_then(|meta| Some((time(&meta.fetched)?, meta.missing.as_slice())));
            if !due(SystemTime::now(), &want, copy, now.every, failed) {
                self.data.catalog_want_handled();
                continue;
            }
            let refreshed = match &now.url {
                // 到点才拉，单拎出去（施工 LW-8，`miyu_kernel::apart`）。
                Some(url) => miyu_kernel::apart::future(self.once_for(url, &missing)).await,
                None => {
                    tracing::warn!(target: TARGET, error = "models.catalog.url has no address", "catalog refresh failed");
                    Refreshed::Failed
                }
            };
            failed = match refreshed {
                Refreshed::Failed => Some(SystemTime::now()),
                Refreshed::Replaced | Refreshed::NotModified => None,
            };
            // 等着这一次的（手里一份都没有时打开列表、第一次接入，`ModelData::wait_for_catalog`）照这一声往下走。
            self.data.catalog_want_handled();
        }
    }

    /// 拉一次 `url`。
    pub async fn once(&self, url: &str) -> Refreshed {
        self.once_for(url, &[]).await
    }

    /// 拉一次 `url`，拉到了（连同 304）把 `missing`（这时配置里写的、目录里查不到的）记进 `meta`。
    async fn once_for(&self, url: &str, missing: &[String]) -> Refreshed {
        match self.fetch(url, missing).await {
            Ok(refreshed) => refreshed,
            Err(error) => {
                tracing::warn!(target: TARGET, error = %error, "catalog refresh failed");
                Refreshed::Failed
            }
        }
    }

    async fn fetch(&self, url: &str, missing: &[String]) -> Result<Refreshed, String> {
        let meta = Meta::read(&self.cache);
        // 缓存的目录本体还在才带 `ETag`：不然 304 了手里什么都没有。
        let etag = meta
            .as_ref()
            .filter(|_| has_copy(&self.cache))
            .and_then(|meta| meta.etag.clone());
        let got = get_streamed(
            Get {
                client: &self.client,
                url,
                headers: &[],
                etag: etag.as_deref(),
                timeout: TIMEOUT,
                limit: LIMIT,
            },
            take,
        )
        .await?;
        let fetched = Timestamp::from_unix_millis(now_millis())
            .map(|at| at.to_string())
            .ok_or("the clock is out of range")?;
        match got {
            Streamed::NotModified => {
                let mut meta = meta.ok_or("not modified without a cached copy")?;
                meta.fetched = fetched;
                meta.missing = missing.to_vec();
                write(&self.cache.join(META), meta.to_json().into_bytes()).await?;
                tracing::info!(target: TARGET, "catalog not modified");
                Ok(Refreshed::NotModified)
            }
            Streamed::Read {
                value: (catalog, digested),
                etag,
            } => {
                let meta = Meta {
                    source: url.to_string(),
                    fetched: fetched.clone(),
                    etag,
                    missing: missing.to_vec(),
                };
                let body = compact(&self.cache);
                write(&body, digested.into_bytes()).await?;
                write(&self.cache.join(META), meta.to_json().into_bytes()).await?;
                tidy(self.cache.clone()).await;
                tracing::info!(
                    target: TARGET,
                    fetched = %fetched,
                    providers = catalog.providers().count(),
                    models = catalog.model_count(),
                    "catalog refreshed"
                );
                // 版本串照写好的那一份算（大小、改动时间是写完以后的）：和以后临时读回来、下次起来时算的对得上。
                let of = self
                    .version
                    .as_ref()
                    .and_then(|version| version.of(&body, &fetched));
                let data = Arc::clone(&self.data);
                let loaded = Loaded {
                    catalog,
                    source: CatalogSource::Cache,
                    fetched,
                };
                // 不常驻时照新目录重算记下的、写盘、还堆（施工 V-25 下）：在阻塞线程里做。
                tokio::task::spawn_blocking(move || data.replace_catalog(loaded, of))
                    .await
                    .map_err(|error| error.to_string())?;
                Ok(Refreshed::Replaced)
            }
        }
    }
}

/// 在阻塞线程里边收边读正文（施工 LW-39）：一遍抽出用得上的格，至少有一家供应商才算好的，顺手照存法写成整理好的一份。
fn take(body: &mut dyn std::io::Read) -> Result<(Catalog, String), String> {
    let read = Catalog::read_from(body)?;
    for skipped in &read.skipped {
        tracing::debug!(target: TARGET, entry = %skipped, "catalog entry skipped");
    }
    if read.catalog.providers().next().is_none() {
        return Err("catalog has no providers".to_string());
    }
    let digested = read.catalog.digest(BODY_OF);
    Ok((read.catalog, digested))
}

/// 拉到新的以后，缓存目录里用不着的删掉（施工 LW-39）：以前的程序留下的原文、快照整理好的那一份（施工 LW-39 起不带快照），
/// 别的写法版本整理好的。删不掉的不管，下次再删。
async fn tidy(cache: PathBuf) {
    let current = compact(&cache);
    let tidied = tokio::task::spawn_blocking(move || {
        let mut stale = vec![cache.join(FILE), cache.join(LEFTOVER_DIGEST)];
        if let Ok(entries) = std::fs::read_dir(&cache) {
            stale.extend(entries.flatten().map(|entry| entry.path()).filter(|path| {
                *path != current
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| {
                            name.starts_with(COMPACT_PREFIX) && name.ends_with(".json")
                        })
            }));
        }
        for path in stale {
            if let Err(error) = std::fs::remove_file(&path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                tracing::debug!(target: TARGET, error = %error, "catalog leftover not removed");
            }
        }
    })
    .await;
    if let Err(error) = tidied {
        tracing::error!(target: TARGET, panic = error.is_panic(), "catalog tidy panicked");
    }
}

/// 在阻塞线程里写 `path`：先写临时文件再改名。
async fn write(path: &Path, bytes: Vec<u8>) -> Result<(), String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || miyu_store::generated::write(&path, &bytes))
        .await
        .map_err(|error| error.to_string())?
        .map(|_| ())
        .map_err(|error| format!("{name} not written: {error}"))
}

/// `meta` 里的时刻；读不懂的当没有。
fn time(text: &str) -> Option<SystemTime> {
    let millis = u64::try_from(Timestamp::parse(text).ok()?.unix_millis()).ok()?;
    Some(UNIX_EPOCH + Duration::from_millis(millis))
}

/// 此刻，Unix 毫秒。
pub(super) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}
