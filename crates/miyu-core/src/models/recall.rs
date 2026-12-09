//! 目录不常驻，核心这一头（施工 V-25 下，`internal/blueprint/models.md`「怎么走」第二条第 2 条）：记下的那份
//! （模型目录拉到的那一处的 `catalog.json`，`miyu_session::ModelData` 管怎么记、怎么换）认哪一份目录、起来时读不读整份目录、临时怎么读。
//!
//! - 版本串 `of`（[`Version::of`]）：缓存里那一份的指纹（正文多大、什么时候改的、`fetched`，程序多大、什么时候改的），加认
//!   原厂的表（`models/vendors.toml`）的内容哈希。对不上的整份作废、重算。
//! - 起来时（[`early`]）：先读记下的那份、算缓存里那一份的版本串，对上了就不读整份目录——省内存就省在这里；对不上、没有、
//!   读不懂的读整份目录（照旧的路），由 `super::begin` 把配置里写过的都查一遍记下、写盘，再放掉整份目录。
//! - 没有缓存目录、不知道程序在哪（指纹算不出来）、没有 `state` 的（测试、`models::routes()`）不走这条：照旧常驻。缓存里
//!   还没拉过的（全新安装、离线）先常驻空的、留着临时读的办法，拉到第一份以后照重启以后的样子改成不常驻，整份目录不留（施工 LW-39，`ModelData::not_fetched`）。

use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use std::time::UNIX_EPOCH;

use miyu_models::catalog::{CatalogSource, Loaded, Recalled};
use miyu_session::{CatalogReader, RECALL_FILE};

use super::catalog;
use crate::TARGET;

/// 算版本串要的：程序在哪、认原厂的表的哈希。后台更新拉到新目录时也照它算（[`super::refresh::Refresher`]）。
#[derive(Debug, Clone)]
pub struct Version {
    /// 程序的真实位置。
    pub program: PathBuf,
    /// 认原厂的表的内容哈希。
    pub vendors: String,
}

impl Version {
    /// 照资源目录的 `models/`（认原厂的表在里面）和程序 `program` 造；表读不了、不知道程序在哪的没有（照旧常驻）。
    pub fn of_places(models: &Path, program: Option<&Path>) -> Option<Version> {
        let text = std::fs::read_to_string(models.join("vendors.toml")).ok()?;
        Some(Version {
            program: program?.to_path_buf(),
            vendors: hash(&text),
        })
    }

    /// 缓存里那一份（正文是 `file`，[`catalog::body`]；`meta` 里写的 `fetched`）的版本串；正文、程序的大小和改动时间读不到
    /// 的没有。
    pub fn of(&self, file: &Path, fetched: &str) -> Option<String> {
        let (len, modified) = stamp(file)?;
        let (program_len, program_modified) = stamp(&self.program)?;
        Some(format!(
            "{} {len} {modified} {fetched} {program_len} {program_modified} vendors={}",
            CatalogSource::Cache.as_str(),
            self.vendors
        ))
    }
}

/// 一个文件的大小和改动时间（纳秒）。
fn stamp(path: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((meta.len(), modified.as_nanos()))
}

/// 认原厂的表的内容哈希：同一个程序算出来的一定一样（换了程序时指纹本来就变了，哈希的算法跟着变也无妨）。
fn hash(text: &str) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(text.as_bytes());
    format!("{:016x}", hasher.finish())
}

/// 起来时读到的（[`early`]）。
pub enum Read {
    /// 整份目录（照旧的路）：都读不了的没有；带上它的版本串的，由 `super::begin` 照它记下配置里写过的、放掉整份目录。
    Full(Option<Loaded>, Option<String>),
    /// 记下的那份，版本对上了：没读整份目录。
    Recalled(Recalled),
}

/// 起来时（在读目录的那个线程里）：`version`、`state`（模型目录拉到的那一处，`DataRoot::model_cache`）、缓存目录 `cache` 都有
/// 的，先读记下的那份，版本串和缓存里那一份的对上了就交回它、不读整份目录，记一行 `INFO catalog recalled`；别的读整份目录。
/// 记下的那份读不懂、写法的版本不对的记一行 `WARN catalog recall unreadable`，当没有。在阻塞线程里调。
pub fn early(cache: Option<&Path>, version: Option<&Version>, state: Option<&Path>) -> Read {
    let (Some(dir), Some(version), Some(state)) = (cache, version, state) else {
        return Read::Full(catalog::load(cache), None);
    };
    let started = Instant::now();
    let current = catalog::Meta::read(dir)
        .map(|meta| meta.fetched)
        .unwrap_or_default();
    let first = version.of(&catalog::body(dir), &current);
    if let (Some(first), Some(recalled)) = (first, read(state))
        && recalled.of() == first
    {
        let (providers, models) = recalled.len();
        tracing::info!(
            target: TARGET,
            source = recalled.source().as_str(),
            fetched = recalled.fetched(),
            providers,
            models,
            ms = started.elapsed().as_millis(),
            "catalog recalled"
        );
        return Read::Recalled(recalled);
    }
    let loaded = catalog::load(Some(dir));
    let of = loaded
        .as_ref()
        .and_then(|loaded| version.of(&catalog::body(dir), &loaded.fetched));
    Read::Full(loaded, of)
}

/// 读拉到的那一处的 `catalog.json`：没有的没有；读不了、读不懂、写法的版本不对的记一行 `WARN`，当没有（整份重算）。
fn read(state: &Path) -> Option<Recalled> {
    let path = state.join(RECALL_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(target: TARGET, error = %error, "catalog recall unreadable");
            return None;
        }
    };
    Recalled::from_json(&text)
        .map_err(
            |error| tracing::warn!(target: TARGET, error = %error, "catalog recall unreadable"),
        )
        .ok()
}

/// 临时读整份目录的办法（交给 `ModelData`）：照起来时同样的路读缓存目录 `cache` 里那一份（读完那一行记 `DEBUG`），连同它的
/// 版本串；版本串算不出来的给空字（和哪一份记下的都对不上，照它重算）。
pub fn reader(cache: PathBuf, version: Version) -> CatalogReader {
    Arc::new(move || {
        let loaded = catalog::load_again(Some(&cache))?;
        let of = version
            .of(&catalog::body(&cache), &loaded.fetched)
            .unwrap_or_default();
        Some((loaded, of))
    })
}
