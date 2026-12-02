//! 在软件源里搜（施工 G-3 下，设计 `37-软件源.md` 第四节第 3 条）：`package.search {"query"?}`。先照 [`super::sync`] 拿索引
//! （本机那份不到 24 小时的直接用），再在索引里照编号、名字、说明搜：几个词都得出现，不分大小写；空的列出全部。施工 PK-10 起
//! 名字、说明哪种语言的都算，来源仓库的名字（`github.com/miyu-agent/miyu-voice` 的 `miyu-voice`）也算；编号、当前语言的名字对上的
//! 排前面，当前语言的说明其次，别的语言、来源仓库才对上的排最后（[`rank`]），同一档照原来的先后。
//!
//! 每一条带人要的：编号、名字、说明（照连接的语言挑）、装着的版本、是不是官方、被拉黑的理由；版本也给（升级、头要比）；给哪几个
//! 包带了内容（`contents`，施工 G-9：im 的商城只列 im 的插件）；带了哪几样、依赖哪几个包（`provides`、`depends`，施工 G-10：
//! 软件市场照种类筛）；Lucide 的图标名、包自带图标的版本（`icon`、`logo`，施工 F-18 下）；许可证（`license`，施工 PV-3）；这一版上的时刻、下载次数、近 7 天的
//! 下载次数（`published`、`downloads`、`downloads_week`，施工 DL-1，索引里有的才写）。
//!
//! 不支持本机的包（施工 PL-2，[`super::look::supported`]）默认不列；`packages.other_systems` 开着的照列，带 `unsupported: true`。

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_source::index::{Entry, Index};

use super::feeds::OFFICIAL;
use crate::Core;
use crate::hello::Peer;
use crate::personas::pick;
use crate::refusal::Refusal;
use crate::settings::SourceSettings;

/// `package.search` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SearchParams {
    /// 搜什么：几个词，空白分开；不写、空的列出全部。
    #[serde(default)]
    query: String,
}

impl SearchParams {
    /// 搜 `query`（她的工具经端口搜，施工 G-6）。
    pub(crate) fn of(query: String) -> SearchParams {
        SearchParams { query }
    }
}

/// `package.search`：回 `{"packages": [...], "generated", "stale"?}`。照先后搜官方的、配置里加的源（施工 U23 下下），每一行带 `source`（源的名字）；别的源里的 `official` 一律是假的，同编号的各列各的。
/// `generated`、`stale` 照官方的；别的源拿不成的跳过，记一行。
pub(crate) async fn search(
    core: &Arc<Core>,
    peer: Peer,
    params: SearchParams,
) -> Result<Value, Refusal> {
    let synced = super::sync::sync(core, false).await?;
    let installed: BTreeMap<String, Option<String>> = core
        .system_packages()
        .iter()
        .map(|found| {
            let version = found.read.as_ref().ok().and_then(|m| m.version.clone());
            (found.id.clone(), version)
        })
        .collect();
    let others = SourceSettings::from(&core.config().resolved().values()).other_systems;
    let words: Vec<String> = params
        .query
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let mut ranked = matching(
        (OFFICIAL, &synced.index),
        &installed,
        (words.as_slice(), others),
        peer.language,
    );
    for feed in super::feeds::feeds(core).iter().skip(1) {
        match super::sync::sync_feed(feed, false).await {
            Ok(other) => ranked.extend(matching(
                (&feed.name, &other.index),
                &installed,
                (words.as_slice(), others),
                peer.language,
            )),
            Err(refusal) => {
                tracing::info!(target: super::super::TARGET, source = feed.name.as_str(), reason = refusal.reason, "package source skipped");
            }
        }
    }
    // 照对上的那一档排（施工 PK-10）：稳定排序，同一档照官方的、别的源、索引里的先后。
    ranked.sort_by_key(|(hit, _)| *hit);
    let rows: Vec<Value> = ranked.into_iter().map(|(_, row)| row).collect();
    let mut answer = json!({"packages": rows, "generated": synced.index.generated});
    if let Some(stale) = synced.stale {
        answer["stale"] = Value::String(stale);
    }
    Ok(answer)
}

/// 源 `source`（名字）的索引 `index` 里合得上 `words` 的那几行，带对上的那一档；不支持本机的，`others`（`packages.other_systems`）
/// 开着的才列。
fn matching(
    (source, index): (&str, &Index),
    installed: &BTreeMap<String, Option<String>>,
    (words, others): (&[String], bool),
    language: &str,
) -> Vec<(Hit, Value)> {
    index
        .packages
        .iter()
        .filter_map(|entry| rank(entry, words, language).map(|hit| (hit, entry)))
        .map(|(hit, entry)| (hit, entry, super::look::supported(entry)))
        .filter(|(_, _, supported)| *supported || others)
        .map(|(hit, entry, supported)| {
            let mut row = json!({
                "package": entry.id,
                "version": entry.version,
                "name": pick(&entry.name, language),
                "summary": pick(&entry.summary, language),
                "official": entry.official && source == OFFICIAL,
                "source": source,
                // 给哪几个包带了内容（施工 G-9）：索引的 `provides` 里的 `content`；没带的是空的。
                "contents": entry.provides.get("content").cloned().unwrap_or_default(),
                // 带了哪几样、依赖哪几个包（施工 G-10，网页的软件市场照种类筛）：索引里的原样，没有的是空的。
                "provides": entry.provides,
                "depends": entry.depends,
                "installed": installed.get(&entry.id).map(|version| version.clone().unwrap_or_default()),
                "blocked": index.blocked(&entry.id, &entry.origin).map(|blocked| blocked.reason.clone()),
            });
            // 不支持本机的（施工 PL-2）：只有 `packages.other_systems` 开着才列得出来。
            if !supported {
                row["unsupported"] = json!(true);
            }
            // 包的种类（施工 G-11）：索引里的原样，以前生成的索引没有的不写。
            if let Some(kind) = &entry.kind {
                row["kind"] = json!(kind);
            }
            // Lucide 的图标名、包自带图标的版本（施工 F-18 下）：索引里有的才写；图用 `package.logo {"from"}` 读，搜索不带图。
            if let Some(icon) = &entry.icon {
                row["icon"] = json!(icon);
            }
            // 许可证（施工 PV-3）：索引里有的才写。
            if let Some(license) = &entry.license {
                row["license"] = json!(license);
            }
            if let Some(logo) = entry.logo.as_ref().filter(|logo| logo.well_formed()) {
                row["logo"] = json!(logo.version());
            }
            // 下载量和排序（施工 DL-1，设计 54 第三节）：索引里有的才写，头照它排最新、下载量、趋势。
            if let Some(published) = &entry.published {
                row["published"] = json!(published);
            }
            if let Some(downloads) = entry.downloads {
                row["downloads"] = json!(downloads);
            }
            if let Some(week) = entry.downloads_week {
                row["downloads_week"] = json!(week);
            }
            (hit, row)
        })
        .collect()
}

/// 一个词在哪对上的（施工 PK-10），越靠前的排越前。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Hit {
    /// 编号、照连接的语言挑的名字。
    Name,
    /// 照连接的语言挑的说明。
    Summary,
    /// 别的语言的名字、说明，来源仓库的名字。
    Elsewhere,
}

/// 每个词都对得上的交回最靠后的那一档（几个词里对得最远的那个定这一行排哪），有一个对不上的是 `None`；没有词的都是 [`Hit::Name`]。
/// 不分大小写。来源仓库只认最后一段（`github.com/miyu-agent/miyu-voice` 的 `miyu-voice`），搜 `github` 不会把全部列出来。
fn rank(entry: &Entry, words: &[String], language: &str) -> Option<Hit> {
    let picked = |phrases: &BTreeMap<String, String>| pick(phrases, language).unwrap_or_default();
    let name = format!("{}\n{}", entry.id, picked(&entry.name)).to_lowercase();
    let summary = picked(&entry.summary).to_lowercase();
    let elsewhere = entry
        .name
        .values()
        .chain(entry.summary.values())
        .map(String::as_str)
        .chain(std::iter::once(repository(&entry.origin)))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
    words.iter().try_fold(Hit::Name, |farthest, word| {
        let hit = if name.contains(word.as_str()) {
            Hit::Name
        } else if summary.contains(word.as_str()) {
            Hit::Summary
        } else if elsewhere.contains(word.as_str()) {
            Hit::Elsewhere
        } else {
            return None;
        };
        Some(farthest.max(hit))
    })
}

/// 来源仓库的名字：`origin` 的最后一段。
fn repository(origin: &str) -> &str {
    origin.rsplit('/').next().unwrap_or(origin)
}

#[cfg(test)]
mod tests;
