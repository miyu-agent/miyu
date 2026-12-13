//! 升级（施工 G-5，设计 `37-软件源.md` 第四节第 6、7 条，照 pacman 的 `-Su`）：`package.upgrades` 盘点、`package.upgrade` 换。
//!
//! - 只碰从软件源装的：认的那一份在家目录这一层、本地库记了来源仓库的（施工 G-4 上）；从本机文件夹、包文件装的不碰（照 pacman
//!   的 `-Qm`）。出厂的、系统的包管理器装的（`distro`）不碰，本地库里留着同编号的旧记录也不碰（施工 FX-7：它们归各自的安装方式
//!   升级；项目主人本机 pacman 装的终端、网页被当成能升的，装的时候要更新的 Miyu、整次失败）。
//! - 索引那一条写了最低要的 Miyu、正在跑的这一版用不了的（施工 FX-7，`miyu_config::package::needs_newer`）不算能升，进
//!   `needs_newer_miyu`，别的照升。
//! - 索引里那一版和装着的不一样就升（不比大小：作者撤回新版也跟着回去）；来源仓库和装的时候不一样的不升，报一句；
//!   `packages.hold` 里的跳过；软件源里没有了的、被拉黑的照用，报一句（第 5 条，装着的人自己定卸不卸）。
//! - 换就是照从软件源装那一条重装这一个（[`super::fetch`]）：缺的新依赖一起装，设置、状态、开关都留着；批过的能力照「来路没变、
//!   旧的接着用」留着（升级一定是来路没变），新版不再要的去掉，新多要的照 `approve` 批，没批的打开时再批（施工 PK-3 上，
//!   `approve.rs`）。看一眼的每一项另带 `source`、`feed`、`capabilities`（带 `held`），另有这一次一起装的新依赖 `with`、「注意」。
//! - 照装的时候记的软件源找（施工 U23 下下，本地库的 `feed`，没记的是官方的）：那个源从配置里删了的、用不了的进 `gone`，
//!   不换到别的源上同名的包（换源就是换信任的对象）；升也照那个源装。

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_source::index::Index;
use miyu_store::packages::{Layer, RUNNING};

use super::super::approve::Approve;
use super::super::notice::{self, Item};
use super::super::packages;
use super::feeds::OFFICIAL;
use super::fetch::{self, SourceParams};
use crate::Core;
use crate::hello::Peer;
use crate::refusal::Refusal;
use crate::reverse::Peer as Reverse;
use crate::settings::SourceSettings;

/// 装着的一个：编号、认的那一份在哪一层（施工 FX-7）、清单写的版本、来源仓库（从软件源装的才有）、从哪个软件源装的（官方的没有，
/// 施工 U23 下下）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Installed {
    id: String,
    layer: Layer,
    version: Option<String>,
    origin: Option<String>,
    feed: Option<String>,
    /// 这一份家目录包是不是受管覆盖副本（施工 IR-2）。
    managed_overlay: bool,
    /// 同编号是否存在系统加装（`distro`）层（存在时绝不走受管覆盖升级）。
    has_distro: bool,
}

/// 这一层用得上的几个源的索引：名字到索引（施工 U23 下下）。
type Indexes = BTreeMap<String, Index>;

/// 盘点的结果。
#[derive(Debug, Default, PartialEq, Eq)]
struct Survey {
    /// 能升的：编号、装着的版本、索引里的版本。
    upgrades: Vec<(String, Option<String>, String)>,
    /// 来源仓库变了的：编号、装的时候的、索引里的。
    moved: Vec<(String, String, String)>,
    /// 软件源里没有了的。
    gone: Vec<String>,
    /// 被拉黑的：编号、理由。
    blocked: Vec<(String, String)>,
    /// `packages.hold` 跳过的。
    held: Vec<String>,
    /// 新版要更新的 Miyu、不升的（施工 FX-7）：编号、索引里的版本、要的 Miyu。
    needs_newer_miyu: Vec<(String, String, String)>,
    /// 本次升级中属于出厂组件受管覆盖的编号（施工 IR-2）：升级安装时写入 `managed_overlay = true`。
    managed: BTreeSet<String>,
}

/// `package.upgrade` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpgradeParams {
    /// 只升这几个；不写的是能升的全部。
    #[serde(default)]
    packages: Option<Vec<String>>,
    /// 只看一眼。
    #[serde(default)]
    preview: bool,
    /// 装的时候就批的能力（施工 PK-3 上）：同 `package.install`，升级的、一起装的新依赖各写各的。
    #[serde(default)]
    approve: Option<Approve>,
}

impl UpgradeParams {
    /// 只升 `only`（没有的是全部），`preview` 的只看一眼（她的工具经端口升，施工 G-6）；`approve` 同协议（施工 PK-3 上）。
    pub(crate) fn of(
        only: Option<String>,
        preview: bool,
        approve: Option<Approve>,
    ) -> UpgradeParams {
        UpgradeParams {
            packages: only.map(|one| vec![one]),
            preview,
            approve,
        }
    }
}

/// `package.upgrades`：回 `{"upgrades", "moved", "gone", "blocked", "held", "needs_newer_miyu", "generated", "stale"?}`。
pub(crate) async fn upgrades(core: &Arc<Core>) -> Result<Value, Refusal> {
    let synced = super::sync::sync(core, false).await?;
    let indexes = indexes(core, &synced.index).await;
    let (survey, _) = survey_core(core, &indexes).await?;
    let mut answer = shown(&survey);
    answer["generated"] = json!(synced.index.generated);
    if let Some(stale) = synced.stale {
        answer["stale"] = Value::String(stale);
    }
    Ok(answer)
}

/// `package.upgrade`：一个一个换；看一眼的回 `{"upgrades", "download", "with", "notice"?}`（施工 PK-3 上起 `upgrades` 每一项多
/// `source`、`feed`、`capabilities`，[`looked`]），真换的回 `{"upgraded"}`（都是 `[{"package", "from", "to"}]`）。
pub(crate) async fn upgrade(
    core: &Arc<Core>,
    peer: Peer,
    caller: Option<&Reverse>,
    params: UpgradeParams,
) -> Result<Value, Refusal> {
    super::super::approve::valid(params.approve.as_ref())?;
    let synced = super::sync::sync(core, false).await?;
    let indexes = indexes(core, &synced.index).await;
    let (survey, feeds) = survey_core(core, &indexes).await?;
    let feed_of = |id: &str| feeds.get(id).cloned().flatten();
    let wanted: Vec<&(String, Option<String>, String)> = survey
        .upgrades
        .iter()
        .filter(|(id, ..)| {
            params
                .packages
                .as_ref()
                .is_none_or(|only| only.contains(id))
        })
        .collect();
    let rows: Vec<Value> = wanted
        .iter()
        .map(|(id, from, to)| json!({"package": id, "from": from, "to": to}))
        .collect();
    if params.preview {
        let download: u64 = wanted
            .iter()
            .filter_map(|(id, ..)| {
                let feed = feed_of(id).unwrap_or_else(|| OFFICIAL.to_string());
                indexes.get(&feed)?.entry(id)
            })
            .filter_map(fetch::pick)
            .map(|file| file.size)
            .sum();
        let mut answer = looked(core, peer, &feeds, rows).await;
        answer["download"] = json!(download);
        return Ok(answer);
    }
    for (id, ..) in &wanted {
        let one = if survey.managed.contains(id) {
            SourceParams::of(id).managed()
        } else {
            match feed_of(id) {
                Some(feed) => SourceParams::from(id, &feed),
                None => SourceParams::of(id),
            }
        };
        let one = one.approving(params.approve.clone());
        fetch::install(core, peer, caller, one).await?;
    }
    Ok(json!({"upgraded": rows}))
}

/// 升级的看一眼（施工 PK-3 上）：每个要升的照从软件源装那一条看一眼（[`fetch::install`] 带 `preview`），`rows` 每一项补上
/// `source`、`feed`、`capabilities`（声明了的才有，带 `held`）；它们一起装的新依赖（不是这一次本来就升的）去重进 `with`，同从
/// 软件源装的那一格；社区的写「注意」。看不成的（缺依赖之类，真升时照旧拒）那一项照旧只有编号、版本。
async fn looked(
    core: &Arc<Core>,
    peer: Peer,
    feeds: &BTreeMap<String, Option<String>>,
    mut rows: Vec<Value>,
) -> Value {
    let upgrading: Vec<String> = rows
        .iter()
        .filter_map(|row| row["package"].as_str().map(str::to_string))
        .collect();
    let mut with: Vec<Value> = Vec::new();
    for row in &mut rows {
        let id = row["package"].as_str().unwrap_or_default().to_string();
        let one = match feeds.get(&id).cloned().flatten() {
            Some(feed) => SourceParams::from(&id, &feed),
            None => SourceParams::of(&id),
        };
        let Ok(glance) = fetch::install(core, peer, None, one.previewing()).await else {
            continue;
        };
        for key in ["source", "feed"] {
            row[key] = glance[key].clone();
        }
        if glance["capabilities"]
            .as_array()
            .is_some_and(|all| !all.is_empty())
        {
            row["capabilities"] = glance["capabilities"].clone();
        }
        for dep in glance["with"].as_array().into_iter().flatten() {
            let named = dep["package"].as_str().unwrap_or_default();
            let seen = with.iter().any(|one| one["package"] == named);
            if !seen && !upgrading.iter().any(|id| id == named) {
                with.push(dep.clone());
            }
        }
    }
    let items: Vec<Item<'_>> = rows
        .iter()
        .chain(&with)
        .filter_map(|one| {
            Some(Item {
                id: one["package"].as_str()?,
                source: one["source"].as_str()?,
            })
        })
        .collect();
    let alone = rows.len() + with.len() == 1;
    let said = notice::notice(core, peer.language, &items, alone);
    let mut answer = json!({"upgrades": rows, "with": with});
    if let Some(said) = said {
        answer["notice"] = said;
    }
    answer
}

/// 用得上的几个源的索引（施工 U23 下下）：官方的是拿好的 `official`，别的照配置拿，拿不成的跳过（它装的包进 `gone`）。
async fn indexes(core: &Arc<Core>, official: &Index) -> Indexes {
    let mut found = Indexes::new();
    found.insert(OFFICIAL.to_string(), official.clone());
    for feed in super::feeds::feeds(core).iter().skip(1) {
        if let Ok(synced) = super::sync::sync_feed(feed, false).await {
            found.insert(feed.name.clone(), synced.index);
        }
    }
    found
}

/// 照装着的包、本地库、配置盘点。另交回每个包是从哪个源装的（官方的没有）。
async fn survey_core(
    core: &Arc<Core>,
    indexes: &Indexes,
) -> Result<(Survey, BTreeMap<String, Option<String>>), Refusal> {
    let all = core.system_packages();
    let mut has_distro: BTreeSet<String> = BTreeSet::new();
    for one in all.iter() {
        if one.layer == Layer::Distro {
            has_distro.insert(one.id.clone());
        }
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let found: Vec<(String, Layer, Option<String>, bool)> = all
        .iter()
        .filter(|one| seen.insert(one.id.clone()))
        .map(|found| {
            let version = found.read.as_ref().ok().and_then(|m| m.version.clone());
            let distro = has_distro.contains(&found.id);
            (found.id.clone(), found.layer, version, distro)
        })
        .collect();
    let root = packages(core).local_root();
    let installed = tokio::task::spawn_blocking(move || {
        found
            .into_iter()
            .map(|(id, layer, version, has_distro)| {
                let desc = miyu_store::packages::local::read(&root, &id).map(|(desc, _)| desc);
                let (origin, feed, managed_overlay) = desc.map_or((None, None, false), |desc| {
                    (desc.origin, desc.feed, desc.managed_overlay)
                });
                Installed {
                    id,
                    layer,
                    version,
                    origin,
                    feed,
                    managed_overlay,
                    has_distro,
                }
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|_| Refusal::INTERNAL)?;
    let hold = SourceSettings::from(&core.config().resolved().values())
        .hold
        .unwrap_or_default();
    let feeds = installed
        .iter()
        .map(|one| (one.id.clone(), one.feed.clone()))
        .collect();
    Ok((survey(&installed, indexes, &hold, RUNNING), feeds))
}

/// 盘点：只看家目录这一层、记了来源仓库的，照它装的时候那个源的索引比（施工 U23 下下）；那个源这一层用不了的进 `gone`。新版要
/// 比正在跑的 `running` 更新的 Miyu 的进 `needs_newer_miyu`（施工 FX-7）。
fn survey(installed: &[Installed], indexes: &Indexes, hold: &[String], running: &str) -> Survey {
    let mut survey = Survey::default();
    for one in installed {
        if one.has_distro || one.layer == Layer::Distro {
            continue;
        }
        if one.layer == Layer::Shipped || (one.layer == Layer::Home && one.managed_overlay) {
            survey_managed(one, indexes, hold, running, &mut survey);
            continue;
        }
        let (Layer::Home, Some(origin)) = (one.layer, &one.origin) else {
            continue;
        };
        let Some(index) = indexes.get(one.feed.as_deref().unwrap_or(OFFICIAL)) else {
            survey.gone.push(one.id.clone());
            continue;
        };
        if let Some(blocked) = index.blocked(&one.id, origin) {
            survey
                .blocked
                .push((one.id.clone(), blocked.reason.clone()));
            continue;
        }
        let Some(entry) = index.entry(&one.id) else {
            survey.gone.push(one.id.clone());
            continue;
        };
        if entry.origin != *origin {
            survey
                .moved
                .push((one.id.clone(), origin.clone(), entry.origin.clone()));
        } else if one.version.as_deref() == Some(entry.version.as_str()) {
        } else if hold.contains(&one.id) {
            survey.held.push(one.id.clone());
        } else if let Some(miyu) = entry
            .miyu
            .as_ref()
            .filter(|miyu| miyu_config::package::needs_newer(running, miyu))
        {
            survey
                .needs_newer_miyu
                .push((one.id.clone(), entry.version.clone(), miyu.clone()));
        } else {
            survey
                .upgrades
                .push((one.id.clone(), one.version.clone(), entry.version.clone()));
        }
    }
    survey
}

/// 盘点出厂组件或其受管覆盖副本（施工 IR-2）：只查官方源、要求 `entry.official` 且版本严格高于当前有效版本，绝不降级。
fn survey_managed(
    one: &Installed,
    indexes: &Indexes,
    hold: &[String],
    running: &str,
    survey: &mut Survey,
) {
    let Some(index) = indexes.get(OFFICIAL) else {
        return;
    };
    let Some(entry) = index.entry(&one.id).filter(|entry| entry.official) else {
        return;
    };
    if let Some(blocked) = index.blocked(&one.id, &entry.origin) {
        survey
            .blocked
            .push((one.id.clone(), blocked.reason.clone()));
        return;
    }
    if one.managed_overlay
        && let Some(origin) = &one.origin
        && entry.origin != *origin
    {
        survey
            .moved
            .push((one.id.clone(), origin.clone(), entry.origin.clone()));
        return;
    }
    let Some(current) = one.version.as_deref() else {
        return;
    };
    if miyu_config::package::version_cmp(&entry.version, current) != Some(Ordering::Greater) {
        return;
    }
    if hold.contains(&one.id) {
        survey.held.push(one.id.clone());
    } else if let Some(miyu) = entry
        .miyu
        .as_ref()
        .filter(|miyu| miyu_config::package::needs_newer(running, miyu))
    {
        survey
            .needs_newer_miyu
            .push((one.id.clone(), entry.version.clone(), miyu.clone()));
    } else {
        survey.managed.insert(one.id.clone());
        survey
            .upgrades
            .push((one.id.clone(), one.version.clone(), entry.version.clone()));
    }
}

/// 盘点写成回应。
fn shown(survey: &Survey) -> Value {
    json!({
        "upgrades": survey.upgrades.iter().map(|(id, from, to)| json!({"package": id, "from": from, "to": to})).collect::<Vec<_>>(),
        "moved": survey.moved.iter().map(|(id, was, now)| json!({"package": id, "was": was, "now": now})).collect::<Vec<_>>(),
        "gone": survey.gone,
        "blocked": survey.blocked.iter().map(|(id, reason)| json!({"package": id, "reason": reason})).collect::<Vec<_>>(),
        "held": survey.held,
        "needs_newer_miyu": survey.needs_newer_miyu.iter().map(|(id, to, miyu)| json!({"package": id, "to": to, "miyu": miyu})).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests;
