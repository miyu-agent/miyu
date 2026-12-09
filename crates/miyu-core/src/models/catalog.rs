//! 读目录（`internal/blueprint/models.md`「怎么走」第二条第 1、2 条，施工 8-7）：只有缓存目录里后台拉的那一份（施工 LW-39：
//! 安装包不再带目录，2026-12-09 项目主人定）。没拉过的（全新安装、一直离线）目录是空的，照样起来，记一行
//! `INFO catalog not fetched`；拉过却读不了的记 `WARN catalog unreadable`、`WARN catalog empty`。
//!
//! 缓存里不留原文，只留整理好的一份（施工 LW-39，[`compact`]）：拉的时候边收边读，读完照存法写下来，以后直接读它。以前的
//! 程序在缓存里留下的原文，第一次读到时照样解一次、改存成整理好的、删掉原文。旁边一份 `models-dev.meta.json`：
//! `{"source":<网址>,"fetched":<时刻>,"etag":…}`。

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use miyu_models::catalog::{Catalog, CatalogSource, DIGEST_VERSION, Loaded};

use crate::TARGET;

/// 原文的文件名：以前的程序在缓存里留下的就是它（施工 LW-39 以后读到就改存、删掉）。
pub const FILE: &str = "models-dev.json";

/// 以前的程序在缓存里留下、这一版用不着的：快照整理好的一份（施工 V-5 中；LW-39 起不随包带快照）。拉到新的时删掉。
pub(crate) const LEFTOVER_DIGEST: &str = "models-dev.digest.json";

/// 缓存里整理好的那一份记的指纹（施工 LW-39）：认不认它只看写法的版本（在文件名里，也在文件里），这一格不变。
pub(crate) const BODY_OF: &str = "cache";

/// 缓存目录 `dir` 里这一份的正文：整理好的一份（[`compact`]），以前的程序留下的原文还在的是那份原文（读到时改存，
/// [`load`]）。版本串照它的大小、改动时间算（`super::recall`）。
pub fn body(dir: &Path) -> PathBuf {
    let raw = dir.join(FILE);
    if raw.is_file() { raw } else { compact(dir) }
}

/// 缓存目录 `dir` 里整理好的那一份（施工 LW-39）：文件名带着写法的版本（`models-dev.compact-v<版本>.json`），写法变了的
/// 程序各读各的，用不着的那一份照「没有」算，到点照样拉。
pub fn compact(dir: &Path) -> PathBuf {
    dir.join(format!("{COMPACT_PREFIX}{DIGEST_VERSION}.json"))
}

/// 缓存里整理好的那一份的文件名前半截，后面接写法的版本。
pub(crate) const COMPACT_PREFIX: &str = "models-dev.compact-v";

/// 旁边那一份的文件名。
pub const META: &str = "models-dev.meta.json";

/// 缓存里那一份旁边的 `meta`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    /// 从哪拉的。
    pub source: String,
    /// 什么时候拉的：RFC 3339 的 UTC 时刻，照字的先后就是时间的先后。
    pub fetched: String,
    /// 上次回的 `ETag`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    /// 拉这一份时，配置里写的、目录里查不到的那一批（施工 LW-39，`super::refresh`）：同一批不再为它补取。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
}

impl Meta {
    /// 读 `dir` 里的 `meta`；没有的、坏的是空的。
    pub fn read(dir: &Path) -> Option<Meta> {
        let text = std::fs::read_to_string(dir.join(META)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// 写成 JSON。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// 测试里让读目录先睡一会儿再读（施工 TMP-3）：像门禁满载时那样慢，看核心放锁之前等不等还在读的那一次。
#[cfg(test)]
pub(crate) static SLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 读缓存目录 `cache`（`<缓存目录>/models`，算不出来的没有）里的目录：读完记 `INFO catalog loaded`（照整理好的一份读的多一格
/// `digest=true`）；没拉过的记 `INFO catalog not fetched`；读不了的记 `WARN catalog unreadable`、`WARN catalog empty`。一个
/// 模型坏了的记一行 `DEBUG`。在阻塞线程里调。
pub fn load(cache: Option<&Path>) -> Option<Loaded> {
    read(cache, true)
}

/// 同 [`load`]，目录不常驻时临时读一份（施工 V-25 下：没记过的输入、要整份目录的地方）：读完那一行记成 `DEBUG`，不然每次
/// `model.list` 都记一行 `INFO`；没拉过的不记。
pub fn load_again(cache: Option<&Path>) -> Option<Loaded> {
    read(cache, false)
}

/// 缓存里有没有一份：整理好的，或者以前的程序留下的原文。整理好的那一份照「在不在」认，不管是不是普通文件：读不了的照读不了记。
pub fn has_copy(dir: &Path) -> bool {
    compact(dir).exists() || dir.join(FILE).is_file()
}

/// [`load`]、[`load_again`]：`startup` 为真时读完记 `INFO`，不然记 `DEBUG`。
fn read(cache: Option<&Path>, startup: bool) -> Option<Loaded> {
    #[cfg(test)]
    if SLOW.load(std::sync::atomic::Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let Some(dir) = cache.filter(|dir| has_copy(dir)) else {
        if startup {
            tracing::info!(target: TARGET, "catalog not fetched");
        }
        return None;
    };
    let started = Instant::now();
    let fetched = Meta::read(dir).map(|meta| meta.fetched).unwrap_or_default();
    let source = CatalogSource::Cache;
    match cached(dir) {
        Ok((catalog, digest)) => {
            loaded(&catalog, &fetched, started, digest, startup);
            Some(Loaded {
                catalog,
                source,
                fetched,
            })
        }
        Err(error) => {
            tracing::warn!(target: TARGET, source = source.as_str(), error = %error, "catalog unreadable");
            tracing::warn!(target: TARGET, "catalog empty");
            None
        }
    }
}

/// 缓存里后台拉的（施工 LW-39）：读整理好的一份（交回的第二格是真）。以前的程序留下了原文的，照原文解，另起线程改存成整理好的、
/// 删掉原文（[`super::digest`]，核心放锁之前等它写完）：原文在就是它比整理好的那一份新（这一版起不再写原文）。
fn cached(dir: &Path) -> Result<(Catalog, bool), String> {
    let raw = dir.join(FILE);
    if raw.is_file() {
        let read = std::fs::read_to_string(&raw)
            .map_err(|error| error.to_string())
            .and_then(|text| Catalog::parse(&text))?;
        skipped(&read.skipped);
        let (catalog, cache) = (read.catalog.clone(), dir.to_path_buf());
        crate::pending::write(|writing| super::digest::keep(cache, catalog, writing));
        return Ok((read.catalog, false));
    }
    let text = std::fs::read_to_string(compact(dir)).map_err(|error| error.to_string())?;
    Catalog::from_digest(&text, BODY_OF)
        .map(|catalog| (catalog, true))
        .ok_or_else(|| "compact copy not readable".to_string())
}

/// 坏了跳过的，一个记一行 `DEBUG`。
fn skipped(skipped: &[String]) {
    for skipped in skipped {
        tracing::debug!(target: TARGET, entry = %skipped, "catalog entry skipped");
    }
}

/// 记一行 `catalog loaded`（`startup` 为真时 `INFO`，临时读的 `DEBUG`）；照整理好的一份读的多一格 `digest=true`。
fn loaded(catalog: &Catalog, fetched: &str, started: Instant, digest: bool, startup: bool) {
    let (providers, models, ms) = (
        catalog.providers().count(),
        catalog.model_count(),
        started.elapsed().as_millis(),
    );
    let source = CatalogSource::Cache.as_str();
    match (startup, digest) {
        (true, true) => {
            tracing::info!(target: TARGET, source, fetched, providers, models, ms, digest, "catalog loaded");
        }
        (true, false) => {
            tracing::info!(target: TARGET, source, fetched, providers, models, ms, "catalog loaded");
        }
        (false, _) => {
            tracing::debug!(target: TARGET, source, fetched, providers, models, ms, digest, "catalog loaded");
        }
    }
}
