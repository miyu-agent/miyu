//! 沿用上一趟收的（施工 DL-4，设计 `54-下载量和排序.md` 第六节）：GitHub 把收录下载包文件也算进 `download_count`，收录每
//! 十五分钟一趟，每趟把每个包文件整个下一遍，没人装的包一天也多出近百次「下载」。文件没变的就不下，照上一份索引里这个包的那一条。
//!
//! - 「没变」照 GitHub 发布资产的 `digest`（`sha256:<十六进制>`）认：它和索引里每个文件的 `sha256` 是同一种哈希，算的是同一串
//!   字节，地址、大小、哈希都对上的就是同一个文件。没有 `digest` 的（GitHub 2025 年以前传的资产）照旁路文件 `collect.json`
//!   记的资产 `id`、`size`、`updated_at` 认，三样都对上才算。
//! - 一个仓库最新的 Release 里的 `.miyu` 要个个都对上、对上的那几条的文件也个个都还在，才整个仓库沿用；差一个都照旧全下。
//!   上一份索引里没有的（编号被别人占了、照编号拉黑了、上一趟读不成）照旧下。
//! - 收录程序换了（`collect.json` 记的 `collector` 和这一趟的不一样，[`Record::collector`]）的一个都不沿用：读清单的规矩可能
//!   变了。上一份索引、`collect.json` 取不到、读不懂的同样全下。
//! - 沿用的只是「这个文件读成什么样」：官方还是社区、编号归谁、拉黑没有照旧每趟重判（`Tally`）；被拉黑的来源仓库
//!   照旧连 Release 都不问。上线时刻、下载次数照旧由生成索引的那一步填。
//! - 沿用的条目带图标的，图标照上一份放在输出目录里的那一份读（Actions 取上一份时一起取），哈希、大小对不上、没有的照旧全下。

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Asset, Gathered, hex};
use crate::index::{Entry, File, Index};

/// 旁路文件的名字：和 `index.json` 放在一处、一起发，不签名。
pub const FILE: &str = "collect.json";

/// `collect.json` 认得的版本。
pub const VERSION: u32 = 1;

/// `collect.json`：这一趟是哪个收录程序收的、收了的每个包文件在 GitHub 上的标识。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// 写法的版本，现在是 [`VERSION`]。
    pub version: u32,
    /// 收录程序的标识：`miyu-index` 程序文件的 SHA-256。核心换了一版、重新编过的都不一样，下一趟照它全下一遍。取不到的没有，
    /// 下一趟不沿用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collector: Option<String>,
    /// 包文件的下载地址到它在 GitHub 上的标识。
    #[serde(default)]
    pub files: BTreeMap<String, Mark>,
}

/// 一个发布资产在 GitHub 上的标识：没有 `digest` 的资产照这三样认没变。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// 资产的编号：删了重传同名的会换。
    pub id: u64,
    /// 字节数。
    pub size: u64,
    /// 资产改过的时刻。
    pub updated_at: String,
}

impl Record {
    /// 读 `collect.json`：读不成的、版本不认得的没有（全下）。
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Record> {
        serde_json::from_slice::<Record>(bytes)
            .ok()
            .filter(|record| record.version == VERSION)
    }
}

/// 上一趟留下的：索引、`collect.json`，图标放在哪个目录（输出目录），和这一趟的收录程序的标识。
pub struct Previous<'a> {
    /// 上一份索引。
    pub index: &'a Index,
    /// 上一份 `collect.json`。
    pub record: &'a Record,
    /// 上一份的图标在这个目录下，照条目里 `logo.path` 找。
    pub logos: &'a Path,
    /// 这一趟的收录程序的标识（[`Record::collector`]）：取不到的没有，一个都不沿用。
    pub collector: Option<&'a str>,
}

impl Previous<'_> {
    /// 能不能沿用：两趟的收录程序是同一个。
    pub(super) fn usable(&self) -> bool {
        self.collector.is_some() && self.record.collector.as_deref() == self.collector
    }
}

/// 一趟下了几个包文件、沿用了几个、照元数据收了几个：印给 Actions 的摘要。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// 下载了的。
    pub downloaded: usize,
    /// 沿用的。
    pub reused: usize,
    /// 照元数据文件收的、没下载的（施工 DL-4 D，[`super::meta`]）。
    pub metadata: usize,
}

/// 来源 `origin` 的仓库最新的 Release 里这几个 `.miyu`（`assets`）能不能整个沿用：能的交回照资产先后、编号第一次出现排的几条
/// （来源、是不是官方的照这一趟，上线时刻、下载次数空着），不能的没有。
pub(super) fn reuse(
    previous: &Previous<'_>,
    assets: &[&Asset],
    (origin, official): (&str, bool),
) -> Option<Vec<Gathered>> {
    if !previous.usable() || assets.is_empty() {
        return None;
    }
    let mut gathered: Vec<Gathered> = Vec::new();
    for asset in assets {
        let url = asset.browser_download_url.as_str();
        let (entry, file) = previous.index.packages.iter().find_map(|entry| {
            let file = entry.files.iter().find(|file| file.url == url)?;
            entry
                .origin
                .eq_ignore_ascii_case(origin)
                .then_some((entry, file))
        })?;
        if !unchanged(asset, file, previous.record.files.get(url)) {
            return None;
        }
        if gathered.iter().any(|one| one.entry.id == entry.id) {
            continue;
        }
        let all_there = entry.files.iter().all(|file| {
            assets
                .iter()
                .any(|asset| asset.browser_download_url == file.url)
        });
        if !all_there {
            return None;
        }
        let logo = match &entry.logo {
            None => None,
            Some(logo) => Some(logo_bytes(previous.logos, logo)?),
        };
        gathered.push(Gathered {
            entry: fresh(entry, origin, official),
            logo,
            note: None,
        });
    }
    Some(gathered)
}

/// 资产 `asset` 是不是上一份索引里的文件 `file`：大小一样，有 `digest` 的照哈希比；没有的照 `collect.json` 记的 `mark` 比
/// 编号、大小、改过的时刻（GitHub 没回编号、时刻的不算）。
fn unchanged(asset: &Asset, file: &File, mark: Option<&Mark>) -> bool {
    if asset.size != file.size {
        return false;
    }
    match &asset.digest {
        Some(digest) => digest
            .strip_prefix("sha256:")
            .is_some_and(|hash| hash.eq_ignore_ascii_case(&file.sha256)),
        None => {
            asset.id != 0
                && !asset.updated_at.is_empty()
                && mark.is_some_and(|mark| {
                    mark.id == asset.id
                        && mark.size == asset.size
                        && mark.updated_at == asset.updated_at
                })
        }
    }
}

/// 上一份放在 `dir` 下的图标：哈希、大小和条目里的对上才算。
fn logo_bytes(dir: &Path, logo: &crate::index::Logo) -> Option<Vec<u8>> {
    let bytes = std::fs::read(dir.join(&logo.path)).ok()?;
    (bytes.len() as u64 == logo.size && hex(&Sha256::digest(&bytes)) == logo.sha256)
        .then_some(bytes)
}

/// 上一份的一条照这一趟收：来源、官方照这一趟，上线时刻、下载次数空着（同 `entry_of`）。
fn fresh(entry: &Entry, origin: &str, official: bool) -> Entry {
    Entry {
        origin: origin.to_string(),
        official,
        published: None,
        downloads: None,
        downloads_week: None,
        ..entry.clone()
    }
}

/// 这几个资产记进 `collect.json`。
pub(super) fn mark(files: &mut BTreeMap<String, Mark>, assets: &[&Asset]) {
    for asset in assets {
        files.insert(
            asset.browser_download_url.clone(),
            Mark {
                id: asset.id,
                size: asset.size,
                updated_at: asset.updated_at.clone(),
            },
        );
    }
}

#[cfg(test)]
mod tests;
