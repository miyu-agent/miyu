//! 包文件旁边的元数据文件（施工 DL-4 D，设计 `37-软件源.md` 第二节第 4 条、第三节第 4 条）：打包（`miyu pkg pack`）在
//! `<编号>-<版本>[-<系统>].miyu` 旁边多写一份 `<同名>.json`（[`file_name`]），里面是收录给这个文件写索引条目要用的全部东西，
//! 打包模板把两样一起传进 Release。官方仓库的收录只下载这份小文件，不再下载包文件（GitHub 把收录的下载算进下载次数，包文件也大）。
//!
//! - 由同一段代码写：[`describe`] 照收录现读的那一套（`read_package`）读刚打好的包文件，所以和收录现读的逐字节一样。
//! - 官方的直接信：哈希、大小要和 GitHub 给这个 `.miyu` 资产的 `digest`、`size` 一样（就是这一个文件的），读法版本 [`READS`]
//!   要一样，文件名、保留编号、图标照收录的规矩再查一遍；装的时候能力审批照包里真实的清单（核心装包时现读），元数据只决定
//!   索引里写什么。哪一样不合的退回下载 `.miyu` 现读，记一笔。
//! - 社区的不信：照旧下载 `.miyu` 现读，有元数据的顺带比一下，读法版本一样而内容不一样的整个仓库这一趟不收（作者传错了、
//!   手改过）。之后靠沿用（[`super::reuse`]）不再下载。
//! - 编号归谁、拉黑、官方还是社区照旧每趟重判（`Tally`）。

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use miyu_config::package::{self, LOGO_MAX_BYTES, Target};

use super::read::{Read, read_package};
use super::save::hash_file;
use super::{Asset, Fetch, Gathered, MOST_FILE, hex};
use crate::archive;
use crate::index::{Entry, File, Logo};

/// 元数据文件名的后缀：接在包文件名后面，`memes-1.0.miyu.json`。不以 `.miyu` 结尾，收录列包文件、数下载次数都不算它。
pub const SUFFIX: &str = ".json";

/// 元数据文件的写法版本。
pub const VERSION: u32 = 1;

/// 读法版本：收录读包文件写条目的那一套（`read_package`、`entry_of`、`provides`、`tools`、图标）出的东西变了就加一，旧的元数据
/// 文件就不再用、退回下载现读。`meta::tests` 里有一份固定的包写成的条目的哈希守着：改了读法而没加一的那条测试红。
pub const READS: u32 = 1;

/// 元数据文件最多多大：条目加一张 base64 的图标（图标最多 256 KiB）。
const MOST_META: u64 = 1 << 20;

/// 一份元数据。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    /// 写法的版本，现在是 [`VERSION`]。
    pub version: u32,
    /// 读法版本，[`READS`]。
    pub reads: u32,
    /// 写它的程序的版本（Miyu 的版本号），给人看的。
    pub miyu: String,
    /// 包文件的名字。
    pub name: String,
    /// 包文件的 SHA-256。
    pub sha256: String,
    /// 包文件的字节数。
    pub size: u64,
    /// 给哪一种系统的；不分系统的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// 索引的那一条：来源空着、不是官方的、没有文件，收录时照这一趟填。
    pub entry: Entry,
    /// 包自带的图标，base64；没有的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    /// 读的时候要记的一笔（图标不收的原因）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 包文件 `name` 的元数据文件名。
#[must_use]
pub fn file_name(name: &str) -> String {
    format!("{name}{SUFFIX}")
}

/// 照收录现读的那一套读包文件 `file`（在 `scratch` 里解开），写成元数据。
///
/// # Errors
///
/// 读不成的（不是包文件、清单写错、文件名和清单对不上、编号是保留的）：英文一句。
pub fn describe(file: &Path, scratch: &Path) -> Result<Meta, String> {
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{}: no file name", file.display()))?;
    let saved = hash_file(file, MOST_FILE)?;
    let read = read_package((name, ""), (file, &saved), scratch, ("", false))?;
    let Read { gathered, file } = read;
    Ok(Meta {
        version: VERSION,
        reads: READS,
        miyu: env!("CARGO_PKG_VERSION").to_string(),
        name: name.to_string(),
        sha256: file.sha256,
        size: file.size,
        target: file.target,
        entry: gathered.entry,
        logo: gathered.logo.map(|bytes| STANDARD.encode(bytes)),
        note: gathered.note,
    })
}

/// 照 [`describe`] 写包文件 `file` 旁边的元数据文件，交回它在哪。
///
/// # Errors
///
/// 同 [`describe`]；写不进的也是。
pub fn write(file: &Path, scratch: &Path) -> Result<PathBuf, String> {
    let meta = describe(file, scratch)?;
    let mut out = file.as_os_str().to_owned();
    out.push(SUFFIX);
    let out = PathBuf::from(out);
    let text = serde_json::to_string_pretty(&meta).map_err(|error| error.to_string())?;
    std::fs::write(&out, format!("{text}\n"))
        .map_err(|error| format!("{}: {error}", out.display()))?;
    Ok(out)
}

/// 拿元数据资产 `meta` 读成一份。
pub(super) fn fetched(fetch: &dyn Fetch, meta: &Asset) -> Result<Meta, String> {
    let bytes = fetch.get(&meta.browser_download_url, MOST_META)?;
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: unreadable, {error}", meta.name))
}

impl Meta {
    /// 照这份元数据给资产 `asset` 写成一条和一格文件，来源、官方照 `source`：版本、哈希、大小、文件名、保留编号、图标都对得上
    /// 才算，不然交回为什么（英文）。
    pub(super) fn read(
        self,
        asset: &Asset,
        (origin, official): (&str, bool),
    ) -> Result<Read, String> {
        let why = |what: &str| format!("{}: {what}", file_name(&asset.name));
        if self.version != VERSION || self.reads != READS {
            return Err(why(&format!("written by another reader ({})", self.miyu)));
        }
        let digest = asset
            .digest
            .as_deref()
            .ok_or_else(|| why("no digest from GitHub"))?;
        if self.name != asset.name
            || digest != format!("sha256:{}", self.sha256)
            || self.size != asset.size
        {
            return Err(why("does not describe this package file"));
        }
        let target = match self.target.as_deref() {
            None => None,
            Some(text) => Some(Target::parse(text).ok_or_else(|| why("unknown target"))?),
        };
        let entry = self.entry;
        if asset.name != archive::file_name(&entry.id, &entry.version, target) {
            return Err(why("file name does not match the id and version"));
        }
        if let Some(problem) = package::reserved_id(&entry.id) {
            return Err(why(&problem.message));
        }
        if !entry.well_formed() || !entry.files.is_empty() {
            return Err(why("bad entry"));
        }
        let logo = logo_of(entry.logo.as_ref(), self.logo.as_deref()).map_err(why)?;
        Ok(Read {
            gathered: Gathered {
                entry: Entry {
                    origin: origin.to_string(),
                    official,
                    published: None,
                    downloads: None,
                    downloads_week: None,
                    ..entry
                },
                logo,
                note: self.note,
            },
            file: File {
                target: target.map(|target| target.as_str().to_string()),
                url: asset.browser_download_url.clone(),
                sha256: self.sha256,
                size: self.size,
            },
        })
    }
}

/// 元数据里的图标：条目写了的要带着、解得开、不超过上限、哈希大小和位置都对得上；没写的不许带。
fn logo_of(logo: Option<&Logo>, bytes: Option<&str>) -> Result<Option<Vec<u8>>, &'static str> {
    let (logo, bytes) = match (logo, bytes) {
        (None, None) => return Ok(None),
        (Some(logo), Some(bytes)) => (logo, bytes),
        _ => return Err("logo does not match the entry"),
    };
    let bytes = STANDARD.decode(bytes).map_err(|_| "logo is not base64")?;
    let extension = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        return Err("logo is not a PNG or WebP");
    };
    let sha256 = hex(&Sha256::digest(&bytes));
    let fits = bytes.len() as u64 <= LOGO_MAX_BYTES
        && logo.size == bytes.len() as u64
        && logo.sha256 == sha256
        && logo.path == Logo::path_for(&sha256, extension);
    fits.then_some(Some(bytes))
        .ok_or("logo does not match the entry")
}

/// 社区的（施工 DL-4 D）：下载现读成的 `read` 和元数据 `meta` 比，读法版本一样而内容不一样的交回为什么；读不成、读法不一样的
/// 不比，交回要记的一笔。
pub(super) fn compare(
    meta: Result<Meta, String>,
    asset: &Asset,
    read: &Read,
) -> Result<Option<String>, String> {
    let meta = match meta {
        Ok(meta) if meta.version == VERSION && meta.reads == READS => meta,
        Ok(meta) => {
            return Ok(Some(format!(
                "{}: written by another reader ({}), not compared",
                file_name(&asset.name),
                meta.miyu
            )));
        }
        Err(why) => return Ok(Some(format!("{why}, not compared"))),
    };
    if asset.digest.is_none() {
        return Ok(Some(format!(
            "{}: no digest from GitHub, not compared",
            file_name(&asset.name)
        )));
    }
    let same = meta
        .read(
            asset,
            (&read.gathered.entry.origin, read.gathered.entry.official),
        )
        .is_ok_and(|said| {
            said.gathered.entry == read.gathered.entry
                && said.gathered.logo == read.gathered.logo
                && said.gathered.note == read.gathered.note
                && said.file == read.file
        });
    if same {
        Ok(None)
    } else {
        Err(format!(
            "{}: does not match the package file",
            file_name(&asset.name)
        ))
    }
}

#[cfg(test)]
mod tests;
