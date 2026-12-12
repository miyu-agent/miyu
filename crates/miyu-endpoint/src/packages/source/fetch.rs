//! 从软件源装（施工 G-4 上，设计 `37-软件源.md` 第四节第 4 条）：`package.install {"source": "<编号>", "preview"?}`。
//!
//! - 先照 [`super::sync`] 拿索引；编号不在索引里的 `unknown_package`。
//! - 依赖照 pacman 自动补：缺的依赖从索引里一起装，先装依赖；索引里也没有的 `depends_missing`（`data.missing`）。依赖带版本
//!   下限的（施工 PK-2）照下限挑：装着的版本够的不动，不够的、没装的照先后找第一个版本够的源一起装（装着的就是一起升），
//!   哪个源都不够的同缺了，`data.missing` 照写的原样（`<编号>>=<版本>`）。
//! - 每个包挑本机能用的那个文件（不分系统的、或者写了本机这一种的），没有的、索引的 `systems` 里没有本机的系统的（施工 PL-2）
//!   `wrong_target`。
//! - 看一眼只照索引说要装哪几个、要下多大、装好以后多大、推荐的还没装的有哪些（施工 IN-3），不下载。
//! - 真装：一次只装一件（`core.packaging`）。照 pacman 分三段（施工 IN-3，设计 `49-装包照pacman.md` 第二节）：先一个一个下完
//!   （[`super::download`]），再一个一个核对 SHA-256，最后一个一个照装包文件那一条装（[`super::super::archive`]），本地库记上
//!   来源仓库；每段的进度推 `package.progress` 给发起的连接（[`super::super::progress`]）。下不成、核对不过的
//!   `download_failed`（`data.why` 是每一处的原因），一个都不装；装到一半出错的，前面装好的留着。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_config::package::Target;
use miyu_source::archive;
use miyu_source::index::{Entry, File, Index};

use super::super::TARGET;
use super::super::approve::{Approve, Arrival, Came};
use super::super::archive::Then;
use super::super::progress::{self, At, Stage};
use super::download::{self, Wanted};
use super::feeds::{Feed, Tier};
use super::sync::Synced;
use crate::Core;
use crate::hello::Peer;
use crate::refusal::Refusal;
use crate::reverse::Peer as Reverse;
use miyu_store::packages::local::Kind;

/// `package.install` 从软件源装的参数：`source` 写编号；只写 `package` 的、那个编号又不是卸掉的出厂包的也走这里（施工 G-4 下：
/// 装只有一个动词，核心判断是装回出厂的还是从软件源装）。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceParams {
    /// 索引里的编号。
    #[serde(alias = "package")]
    source: String,
    /// 从哪个软件源装（施工 U23 下下）：配置里起的名字、`official`；不写的照先后找（官方的、系统配置加的、自己加的）。
    #[serde(default)]
    from: Option<String>,
    /// 只看一眼。
    #[serde(default)]
    preview: bool,
    /// 装的时候就批的能力（施工 PK-3 上，`approve.rs`）：编号到能力名，要装的、一起装的依赖各写各的。
    #[serde(default)]
    approve: Option<Approve>,
    /// 本次是经官方软件源升级出厂组件时写下的受管覆盖副本（施工 IR-2，不从协议参数读）。
    #[serde(skip)]
    managed_overlay: bool,
}

impl SourceParams {
    /// 真装编号是 `id` 的（升级照它一个一个换，施工 G-5）。
    pub(crate) fn of(id: &str) -> SourceParams {
        SourceParams {
            source: id.to_string(),
            from: None,
            preview: false,
            approve: None,
            managed_overlay: false,
        }
    }

    /// 从源 `feed` 真装编号是 `id` 的（施工 U23 下下：升级照装的时候那个源换）。
    pub(crate) fn from(id: &str, feed: &str) -> SourceParams {
        SourceParams {
            source: id.to_string(),
            from: Some(feed.to_string()),
            preview: false,
            approve: None,
            managed_overlay: false,
        }
    }

    /// 只看一眼（施工 PK-3 上：升级的看一眼照它一个一个看来源、能力）。
    pub(crate) fn previewing(mut self) -> SourceParams {
        self.preview = true;
        self
    }

    /// 照这一张表批能力（施工 PK-3 上：命令行、她的工具照看一眼的那一份带上）。
    pub(crate) fn approving(mut self, approve: Option<Approve>) -> SourceParams {
        self.approve = approve;
        self
    }

    /// 标记为受管覆盖升级（施工 IR-2）：只在升级出厂组件时使用。
    pub(crate) fn managed(mut self) -> SourceParams {
        self.managed_overlay = true;
        self
    }

    /// 看一眼编号是 `id` 的（她的工具问人之前，施工 G-6）。
    pub(crate) fn looking(id: &str) -> SourceParams {
        SourceParams {
            source: id.to_string(),
            from: None,
            preview: true,
            approve: None,
            managed_overlay: false,
        }
    }
}

/// 这一条 `package.install` 是不是从软件源装：写了 `source` 的；只写了 `package`、那个编号出厂、系统加装两层都没有的（这两层
/// 的编号照旧是装回来：卸掉了的装回来，没卸的 `already_installed`；施工 SD-1补 加上系统加装的，施工 PK-13 改了没卸的原因）。
pub(crate) fn wanted(core: &Core, params: &Value) -> bool {
    if params.get("source").is_some() {
        return true;
    }
    match (
        params.get("package").and_then(Value::as_str),
        params.get("path"),
    ) {
        // 组名（施工 BS-1 下中）照装回出厂的那一路走。
        (Some(id), None) => {
            !crate::packages::underneath(core, id) && !crate::packages::group::is_group(core, id)
        }
        _ => false,
    }
}

/// 要装的一个：从哪个源、索引里那一条、挑好的文件、文件名。
pub(super) struct Step<'a> {
    pub(super) feed: &'a Feed,
    pub(super) entry: &'a Entry,
    pub(super) file: &'a File,
    name: String,
}

/// 从软件源装 `params.source`。
pub(crate) async fn install(
    core: &Arc<Core>,
    peer: Peer,
    caller: Option<&Reverse>,
    params: SourceParams,
) -> Result<Value, Refusal> {
    if !miyu_store::personas::valid(&params.source) {
        return Err(Refusal::BAD_PARAMS);
    }
    super::super::approve::valid(params.approve.as_ref())?;
    let indexes = chosen(core, &params).await?;
    let seen = core.system_packages();
    let installed: Installed = seen
        .iter()
        .map(|found| {
            let version = found
                .read
                .as_ref()
                .ok()
                .and_then(|read| read.version.clone());
            (found.id.clone(), version)
        })
        .collect();
    let steps = plan(&indexes, &params.source, &installed)?;
    if params.preview {
        return Ok(super::glance::preview(
            (core, peer.language),
            &indexes,
            &steps,
            &seen,
        ));
    }
    let _one_at_a_time = core.packaging.lock().await;
    let cache = core.root.package_downloads();
    let count = steps.len();
    let mut files = Vec::with_capacity(count);
    for (n, step) in steps.iter().enumerate() {
        let report = progress::downloading(caller, &step.entry.id, At::nth(n, count));
        let wanted = Wanted {
            name: &step.name,
            file: step.file,
            mirrors: step.feed.mirrors(),
        };
        let file = download::fetch(&cache, &wanted, &report)
            .await
            .map_err(Refusal::download_failed)?;
        files.push(file);
    }
    for (n, (step, file)) in steps.iter().zip(&files).enumerate() {
        progress::stage(caller, &step.entry.id, Stage::Verify, At::nth(n, count));
        download::verify(file, step.file)
            .await
            .map_err(Refusal::download_failed)?;
    }
    let mut answer = Value::Null;
    let mut with = Vec::new();
    for (n, (step, file)) in steps.iter().zip(&files).enumerate() {
        progress::stage(caller, &step.entry.id, Stage::Install, At::nth(n, count));
        // 来路随装一起交下去（施工 PK-3 上）：本地库记它，照装之前记的判断前面批过的接不接着用。
        let came = came(step.feed, step.entry);
        let arrival = Arrival {
            approve: params.approve.as_ref(),
            came: Some(&came),
            managed_overlay: params.managed_overlay && step.entry.id == params.source,
        };
        answer = super::super::archive::install(
            core,
            peer,
            file,
            (Then::Install(arrival), Some(step.entry.id.as_str())),
            None,
        )
        .await?;
        if step.entry.id != params.source {
            with.push(step.entry.id.clone());
        }
    }
    if !with.is_empty() {
        answer["with"] = json!(with);
    }
    Ok(answer)
}

/// 从源 `feed` 装索引里的 `entry` 的来路：来源仓库，非官方的源另记名字（同本地库 `desc`，施工 U23 下下）。
pub(super) fn came(feed: &Feed, entry: &Entry) -> Came {
    Came {
        origin: entry.origin.clone(),
        feed: (feed.tier != Tier::Official).then(|| feed.name.clone()),
        kind: match super::glance::source(feed, entry) {
            "official" => Kind::Official,
            _ => Kind::Community,
        },
    }
}

/// 装要用的几个源的索引（施工 U23 下下）：挑中的那个在前，依赖在它里面找不到的再照官方的找。
pub(super) type Indexes = Vec<(Feed, Index)>;

/// 挑从哪个源装（[`found`]），依赖在它里面找不到的再照官方的找：非官方的另带上官方的索引。
async fn chosen(core: &Arc<Core>, params: &SourceParams) -> Result<Indexes, Refusal> {
    let (feed, synced) = found(core, &params.source, params.from.as_deref()).await?;
    let mut indexes = vec![(feed.clone(), synced.index)];
    if feed.tier != Tier::Official {
        let official = super::feeds::official(core);
        if let Ok(synced) = super::sync::sync_feed(&official, false).await {
            indexes.push((official, synced.index));
        }
    }
    Ok(indexes)
}

/// 编号 `id` 在哪个源里：写了 `from` 的只看那一个，没写的照先后（官方的、配置里加的）找第一个有这个编号的，交回那个源和它的
/// 索引（`package.info` 查软件源也照它找，施工 IN-2）。官方的拿不成、别的源也没有的照官方的拒；`from` 写的源没有的
/// `unknown_source`；都没有的 `unknown_package`。别的源拿不成的跳过，记一行。
pub(crate) async fn found(
    core: &Arc<Core>,
    id: &str,
    from: Option<&str>,
) -> Result<(Feed, Synced), Refusal> {
    let feeds = super::feeds::feeds(core);
    let wanted: Vec<&Feed> = feeds
        .iter()
        .filter(|feed| from.is_none_or(|name| feed.name == name))
        .collect();
    if wanted.is_empty() {
        return Err(Refusal::UNKNOWN_SOURCE);
    }
    let mut failed = None;
    for feed in wanted {
        match super::sync::sync_feed(feed, false).await {
            Ok(synced) if synced.index.entry(id).is_some() => return Ok((feed.clone(), synced)),
            Ok(_) => {}
            Err(refusal) if feed.tier == Tier::Official || from.is_some() => {
                failed.get_or_insert(refusal);
            }
            Err(refusal) => {
                tracing::info!(target: TARGET, source = feed.name.as_str(), reason = refusal.reason, "package source skipped");
            }
        }
    }
    Err(failed.unwrap_or(Refusal::UNKNOWN_PACKAGE))
}

/// 装着的包：编号到清单写的版本（没写的、读坏了的是空的），照它看依赖的版本下限够不够（施工 PK-2）。
type Installed = BTreeMap<String, Option<String>>;

/// 照依赖排好先后：依赖在前，要装的那个最后；装着的、版本够的依赖不再装。要装的照 `indexes` 头一个找，依赖照先后找。
fn plan<'a>(
    indexes: &'a Indexes,
    id: &str,
    installed: &Installed,
) -> Result<Vec<Step<'a>>, Refusal> {
    let (feed, index) = indexes.first().ok_or(Refusal::UNKNOWN_PACKAGE)?;
    let target = index.entry(id).ok_or(Refusal::UNKNOWN_PACKAGE)?;
    let mut walk = Walk {
        indexes,
        installed,
        seen: BTreeSet::new(),
        order: Vec::new(),
        missing: Vec::new(),
    };
    walk.visit((feed, target));
    if !walk.missing.is_empty() {
        return Err(Refusal::depends_missing(&walk.missing));
    }
    walk.order
        .into_iter()
        .map(|(feed, entry)| {
            let file = pick(entry).ok_or(Refusal::WRONG_TARGET)?;
            let target = file.target.as_deref().and_then(Target::parse);
            Ok(Step {
                feed,
                entry,
                file,
                name: archive::file_name(&entry.id, &entry.version, target),
            })
        })
        .collect()
}

/// 排依赖时手里的：找的几个源、装着的，排过的编号、排好的先后、缺的（照写的原样）。
struct Walk<'a, 'i> {
    indexes: &'a Indexes,
    installed: &'i Installed,
    seen: BTreeSet<String>,
    order: Vec<(&'a Feed, &'a Entry)>,
    missing: Vec<String>,
}

impl<'a> Walk<'a, '_> {
    /// 深度优先：先排它的依赖，再排它自己；排过的、装着的版本够的依赖跳过（依赖成环的也停得下来）。
    fn visit(&mut self, (feed, entry): (&'a Feed, &'a Entry)) {
        if !self.seen.insert(entry.id.clone()) {
            return;
        }
        for dep in entry.depends_on() {
            let have = self.installed.get(&dep.id);
            if have.is_some_and(|version| dep.fits(version.as_deref())) {
                continue;
            }
            if self.seen.contains(&dep.id) {
                // 排过的照排进去的那一份比；还在排的（成环）当够。
                let planned = self.order.iter().find(|(_, one)| one.id == dep.id);
                if planned.is_none_or(|(_, one)| dep.fits(Some(&one.version))) {
                    continue;
                }
                self.lack(dep.to_string());
                continue;
            }
            // 没装的、装着不够的：照先后找第一个版本够的（施工 PK-2，索引里每个源只列最新的一版）。
            let found = self.indexes.iter().find_map(|(feed, index)| {
                let one = index.entry(&dep.id)?;
                dep.fits(Some(&one.version)).then_some((feed, one))
            });
            match found {
                Some(found) => self.visit(found),
                None => self.lack(dep.to_string()),
            }
        }
        self.order.push((feed, entry));
    }

    /// 记一个缺的，不重复。
    fn lack(&mut self, written: String) {
        if !self.missing.contains(&written) {
            self.missing.push(written);
        }
    }
}

/// 本机能用的那个文件：写了本机这一种的先，不分系统的其次。
pub(super) fn pick(entry: &Entry) -> Option<&File> {
    let here = Target::here().map(Target::as_str);
    if !super::look::supported(entry) {
        return None;
    }
    entry
        .files
        .iter()
        .find(|file| file.target.is_some() && file.target.as_deref() == here)
        .or_else(|| entry.files.iter().find(|file| file.target.is_none()))
}

#[cfg(test)]
mod tests;
