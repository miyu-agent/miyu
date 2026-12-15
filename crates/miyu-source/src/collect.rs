//! 收录（施工 G-2 下，设计 `37-软件源.md` 第三节第 4、5 条）：照 [`Rules`] 列出仓库，读每个仓库最新的 Release 里的 `.miyu`，
//! 下载、算哈希、解开照 Miyu 自己那一套读清单，写成索引的一条。编号先到先得（`names.toml`），拉黑的去掉，官方的标上。
//!
//! - 一个仓库最新的 Release 里可以有几个包（施工 G-16：扩展和它带的插件住一个仓库）；照编号分开，每个编号各自收成一条、各自
//!   先到先得。同一个编号的几个文件要是同一个版本：不分系统的一个文件，或者一种系统一个文件；文件名要和清单对得上
//!   （[`archive::file_name`]）。对不上的、读不成的整个仓库这一次不收，记一笔。
//! - 网络走 [`Fetch`]：小程序接 HTTP，测试接内存里的一张表。
//! - 包自带的图标（施工 F-18 下，`[package] logo`）从包文件里取出来，放进 [`Collected::logos`]（照 [`crate::index::Logo::path_for`]），和索引
//!   一起发；条目记位置、哈希、大小。在包目录外、不是 PNG / WebP、超过 [`miyu_config::package::LOGO_MAX_BYTES`] 的不收图标、记一笔，包照收。
//! - 社区那种来源（`kind = "topic"`，施工 CC-1，第三节第 5 条）：照 GitHub 的搜索列出打了话题的仓库（`topic` 模块管跳过谁），
//!   和官方的走同一条路收，`official` 照在不在 `official.toml`。官方来源已经列了的不再列一遍：官方那一条为准。不晾，
//!   打了话题的最新 Release 下一趟就收；作恶的事后写进 `blocked.toml`（2026-11-02 项目主人定）。
//! - 来源仓库被拉黑的（`blocked.toml` 写了 `origin`）连 Release 都不问：社区仓库能把包文件做得很大，拉黑了就别再下。
//! - 文件没变的不再下载（施工 DL-4）：GitHub 把收录的下载也算进下载次数，照上一份沿用（[`reuse`]，[`collect_from`]）。

mod folder;
pub mod meta;
mod read;
pub mod reuse;
pub mod rules;
mod save;
mod tally;
mod topic;

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::archive;
use crate::index::{Entry, File, Index, VERSION};
pub use folder::from_folder;
use read::{Read, read_package};
use reuse::{Counts, Previous, Record};
pub use rules::{Rules, Source};
pub use save::{Saved, hash_file, save};
use tally::Tally;

/// 一个包文件最多多大。
pub const MOST_FILE: u64 = 2 << 30;

/// Release 的说明最多多大。
const MOST_RELEASE: u64 = 4 << 20;

/// 拿一个地址的内容。
pub trait Fetch {
    /// 拿 `url` 的全部字节，最多 `limit` 字节：小的 JSON 回应（Release 的说明、搜索结果、发布列表）用它。
    ///
    /// # Errors
    ///
    /// 拿不到、超过 `limit`：英文一句。
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, String>;

    /// 把 `url` 的内容边收边写进新文件 `to`，顺带算 SHA-256、数字节（施工 DL-4 C2）：包文件最大 [`MOST_FILE`]，不整个读进
    /// 内存。实现照 [`save()`] 写。
    ///
    /// # Errors
    ///
    /// 拿不到、写不进、超过 `limit`：英文一句；半截文件删掉。
    fn save(&self, url: &str, limit: u64, to: &Path) -> Result<Saved, String>;
}

/// 收完的：索引（没签名）、更新过的 `names.toml`、这一趟的记录（给 Actions 的摘要）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collected {
    /// 索引。
    pub index: Index,
    /// 编号到来源仓库，这一趟新占的加上了。
    pub names: BTreeMap<String, String>,
    /// 一行一件事：收了的、跳过的和为什么。
    pub notes: Vec<String>,
    /// 收了的包自带的图标（施工 F-18 下）：相对输出目录的位置（同条目里 `logo.path`）到字节。
    pub logos: BTreeMap<String, Vec<u8>>,
    /// 这一趟的 `collect.json`（施工 DL-4）：收成了的仓库里每个包文件的标识；`collector` 空着，由小程序填。
    pub record: Record,
    /// 下了几个包文件、沿用了几个。
    pub counts: Counts,
}

/// 一个仓库里的一个包收成的：一条、它的图标、要记的一笔。
struct Gathered {
    entry: Entry,
    logo: Option<Vec<u8>>,
    note: Option<String>,
}

/// GitHub 的 Release 说明里用得上的。
#[derive(Debug, Deserialize)]
struct Release {
    #[serde(default)]
    assets: Vec<Asset>,
}

/// 发布资产：`id`、`size`、`updated_at`、`digest` 认没变（施工 DL-4，[`reuse`]）；GitHub 没回的空着。
#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    id: u64,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    digest: Option<String>,
}

/// 照 `rules` 收一趟，每个包文件都下。`api` 是 GitHub API 的地址（`https://api.github.com`），`scratch` 是解包用的空目录，
/// `generated` 写进索引的时刻。
pub fn collect(
    rules: &Rules,
    fetch: &dyn Fetch,
    api: &str,
    scratch: &Path,
    generated: &str,
) -> Collected {
    collect_from(rules, fetch, api, scratch, generated, None)
}

/// 同 [`collect`]，有上一趟留下的（`previous`）照它沿用没变的文件、不下载（施工 DL-4，[`reuse`]）。
pub fn collect_from(
    rules: &Rules,
    fetch: &dyn Fetch,
    api: &str,
    scratch: &Path,
    generated: &str,
    previous: Option<&Previous<'_>>,
) -> Collected {
    let mut notes = Vec::new();
    let previous = match previous {
        Some(previous) if !previous.usable() => {
            notes.push("collector changed since the last run, downloading every file".to_string());
            None
        }
        other => other,
    };
    let mut repos: Vec<String> = Vec::new();
    for source in &rules.sources {
        match source {
            Source::Official => {
                for repo in &rules.official {
                    if !has_repo(&repos, repo) {
                        repos.push(repo.clone());
                    }
                }
            }
            Source::Topic(topic) => {
                for repo in topic::search(topic, fetch, api, &mut notes) {
                    if has_repo(&repos, &repo) {
                        notes.push(format!("{repo}: skipped in topic {topic}, already listed"));
                    } else {
                        repos.push(repo);
                    }
                }
            }
        }
    }
    let mut names = rules.names.clone();
    let mut packages: Vec<Entry> = Vec::new();
    let mut logos = BTreeMap::new();
    let mut record = Record {
        version: reuse::VERSION,
        ..Record::default()
    };
    let mut counts = Counts::default();
    for (n, repo) in repos.iter().enumerate() {
        let origin = rules::origin(repo);
        if let Some(blocked) = rules
            .blocked
            .iter()
            .find(|blocked| blocked.origin.as_deref() == Some(origin.as_str()))
        {
            notes.push(format!("{repo}: blocked, {}", blocked.reason));
            continue;
        }
        let official = has_repo(&rules.official, repo);
        let place = scratch.join(n.to_string());
        let gathered = one_repo(
            repo,
            (&origin, official),
            (fetch, api),
            &place,
            (previous, &mut record, &mut counts, &mut notes),
        );
        discard(&place);
        let gathered = match gathered {
            Ok(all) => all,
            Err(why) => {
                notes.push(format!("{repo}: skipped, {why}"));
                continue;
            }
        };
        for one in gathered {
            let mut tally = Tally {
                names: &mut names,
                notes: &mut notes,
                logos: &mut logos,
                packages: &mut packages,
            };
            tally.take(one, repo, &origin, rules);
        }
    }
    packages.sort_by(|a, b| a.id.cmp(&b.id));
    Collected {
        index: Index {
            version: VERSION,
            generated: generated.to_string(),
            packages,
            blocked: rules.blocked.clone(),
        },
        names,
        notes,
        logos,
        record,
        counts,
    }
}

/// `repo` 在不在 `repos` 里：GitHub 的 `owner/repo` 不分大小写，搜索交回的写法可能和 `official.toml` 的不一样。
fn has_repo(repos: &[String], repo: &str) -> bool {
    repos.iter().any(|listed| listed.eq_ignore_ascii_case(repo))
}

/// 一个仓库最新的 Release 收成的几个包，照编号第一次出现的先后。`previous` 有、文件都没变的照它沿用，不下载；收成了的包文件
/// 记进 `record`，下了几个、沿用了几个记进 `counts`。
fn one_repo(
    repo: &str,
    (origin, official): (&str, bool),
    (fetch, api): (&dyn Fetch, &str),
    place: &Path,
    (previous, record, counts, notes): (
        Option<&Previous<'_>>,
        &mut Record,
        &mut Counts,
        &mut Vec<String>,
    ),
) -> Result<Vec<Gathered>, String> {
    let url = format!("{}/repos/{repo}/releases/latest", api.trim_end_matches('/'));
    let release: Release = serde_json::from_slice(&fetch.get(&url, MOST_RELEASE)?)
        .map_err(|error| format!("unreadable release: {error}"))?;
    let assets: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|asset| asset.name.ends_with(&format!(".{}", archive::EXTENSION)))
        .collect();
    if let Some(kept) =
        previous.and_then(|previous| reuse::reuse(previous, &assets, (origin, official)))
    {
        counts.reused += assets.len();
        reuse::mark(&mut record.files, &assets);
        return Ok(kept);
    }
    let mut gathered: Vec<(Gathered, Vec<File>)> = Vec::new();
    for (n, asset) in assets.iter().enumerate() {
        let meta = release
            .assets
            .iter()
            .find(|meta| meta.name == meta::file_name(&asset.name));
        let dir = place.join(n.to_string());
        let read = obtain(
            fetch,
            (asset, meta),
            &dir,
            (origin, official),
            (counts, notes),
        )?;
        let Read {
            gathered: one,
            file,
        } = read;
        match gathered
            .iter_mut()
            .find(|(first, _)| first.entry.id == one.entry.id)
        {
            None => gathered.push((one, vec![file])),
            Some((first, _)) if first.entry.version != one.entry.version => {
                return Err(format!(
                    "files of {} in different versions in one release",
                    one.entry.id
                ));
            }
            Some((first, files)) => {
                first.entry.installed = first.entry.installed.max(one.entry.installed);
                files.push(file);
            }
        }
    }
    if gathered.is_empty() {
        return Err("no package file in the latest release".to_string());
    }
    reuse::mark(&mut record.files, &assets);
    Ok(gathered
        .into_iter()
        .map(|(mut one, mut files)| {
            files.sort_by(|a, b| a.target.cmp(&b.target));
            one.entry.files = files;
            one
        })
        .collect())
}

/// 一个包文件读成一条（施工 DL-4 D）：官方的有元数据文件的照它，不下载包文件；用不了的记一笔、退回下载现读。社区的照旧
/// 下载现读，有元数据的顺带比一下，对不上的不收（[`meta`]）。
fn obtain(
    fetch: &dyn Fetch,
    (asset, meta): (&Asset, Option<&Asset>),
    dir: &Path,
    (origin, official): (&str, bool),
    (counts, notes): (&mut Counts, &mut Vec<String>),
) -> Result<Read, String> {
    if official && let Some(meta) = meta {
        match meta::fetched(fetch, meta).and_then(|got| got.read(asset, (origin, official))) {
            Ok(read) => {
                counts.metadata += 1;
                return Ok(read);
            }
            Err(why) => notes.push(format!("{origin}: {why}, downloading the package file")),
        }
    }
    counts.downloaded += 1;
    let read = download(fetch, asset, dir, (origin, official))?;
    if !official
        && let Some(meta) = meta
        && let Some(note) = meta::compare(meta::fetched(fetch, meta), asset, &read)?
    {
        notes.push(format!("{origin}: {note}"));
    }
    Ok(read)
}

/// 下载一个包文件到 `dir` 里、读成一条（施工 DL-4 C2）：边收边写盘；GitHub 给了 `digest` 的，下下来的哈希要和它一样。
fn download(
    fetch: &dyn Fetch,
    asset: &Asset,
    dir: &Path,
    source: (&str, bool),
) -> Result<Read, String> {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let file = dir.join("package.miyu");
    let saved = fetch.save(&asset.browser_download_url, MOST_FILE, &file)?;
    if let Some(digest) = &asset.digest
        && *digest != format!("sha256:{}", saved.sha256)
    {
        return Err(format!(
            "{}: downloaded bytes do not match the release digest",
            asset.name
        ));
    }
    read_package(
        (&asset.name, &asset.browser_download_url),
        (&file, &saved),
        dir,
        source,
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 删掉解包用的目录；删不掉的留着。
#[expect(
    clippy::let_underscore_must_use,
    reason = "解包用的临时目录删不掉就留着，收录照样往下走"
)]
fn discard(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(test)]
mod tests;
