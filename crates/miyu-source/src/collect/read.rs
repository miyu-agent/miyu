//! 读一个包文件（施工 G-2 下，DL-4 C2 从 `collect.rs` 挪出来）：解开、照 Miyu 自己那一套读清单，写成索引的一条和一格文件。

use std::path::Path;

use sha2::{Digest, Sha256};

use miyu_config::package::{self, LOGO_MAX_BYTES, Manifest, Target};

use super::save::Saved;
use super::{Gathered, hex};
use crate::archive;
use crate::index::{Entry, File, Logo};

/// 一个包文件读成的：这一条（还没有文件）、它的图标、要记的一笔，和它作为一个文件的那一格。
pub(super) struct Read {
    pub(super) gathered: Gathered,
    pub(super) file: File,
}

/// 读一个包文件（名字 `name`，下载地址 `url`，在磁盘上的 `file`，它的哈希、大小 `saved`）：在 `dir` 里解开，照 Miyu 自己那一套
/// 读清单，写成一条和一格文件。`source` 是来源（`origin`）和是不是官方的。文件名要和清单对得上，读不成的交回为什么（英文）。
/// 包文件不整个读进内存（施工 DL-4 C2）：下载时边收边写盘（[`super::Fetch::save`]），解开照旧是边读边解（`archive::unpack`）。
pub(super) fn read_package(
    (name, url): (&str, &str),
    (file, saved): (&Path, &Saved),
    dir: &Path,
    (origin, official): (&str, bool),
) -> Result<Read, String> {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let unpacked =
        archive::unpack(file, &dir.join("unpacked")).map_err(|error| format!("{name}: {error}"))?;
    // 编号是数据根里保留的名字的不收（施工 FH-5下，设计 55 第三节第 3 条）：装不上的包不进索引，也不占编号。
    if let Some(problem) = package::reserved_id(&unpacked.id) {
        return Err(format!("{name}: {}", problem.message));
    }
    let text = std::fs::read_to_string(unpacked.folder.join("package.toml"))
        .map_err(|_| format!("{name}: no package.toml"))?;
    let manifest = package::read(&text).map_err(|problem| format!("{name}: {problem}"))?;
    let version = manifest
        .version
        .clone()
        .ok_or_else(|| format!("{name}: no version"))?;
    let target = target_of(name, &unpacked.id, &version, &manifest.targets)?;
    let mut entry = entry_of(
        &unpacked.id,
        &version,
        &manifest,
        &unpacked.folder,
        origin,
        official,
    );
    entry.installed = Some(unpacked.bytes);
    entry.miyu = package::wanted_miyu(&text);
    let (mut logo, mut note) = (None, None);
    match logo_of(&manifest, &unpacked.folder) {
        Ok(Some((at, bytes))) => {
            entry.logo = Some(at);
            logo = Some(bytes);
        }
        Ok(None) => {}
        Err(why) => note = Some(format!("logo left out, {why}")),
    }
    Ok(Read {
        gathered: Gathered { entry, logo, note },
        file: File {
            target,
            url: url.to_string(),
            sha256: saved.sha256.clone(),
            size: saved.size,
        },
    })
}

/// 包自带的图标：清单写了的照包目录里的真实位置读，认 PNG、WebP 开头的字节，不超过 [`LOGO_MAX_BYTES`]。没写的没有；不合的
/// 交回为什么（英文）。边长不在这里量：打包时已经缩过，客户端读的时候再查。
fn logo_of(manifest: &Manifest, folder: &Path) -> Result<Option<(Logo, Vec<u8>)>, String> {
    let Some(path) = manifest.logo.as_deref() else {
        return Ok(None);
    };
    let root = std::fs::canonicalize(folder).map_err(|error| error.to_string())?;
    let real = std::fs::canonicalize(folder.join(path))
        .ok()
        .filter(|real| real.starts_with(&root) && real.is_file())
        .ok_or_else(|| format!("{path} is not in the package"))?;
    let size = std::fs::metadata(&real)
        .map_err(|error| error.to_string())?
        .len();
    if size > LOGO_MAX_BYTES {
        return Err(format!("{path} is over {LOGO_MAX_BYTES} bytes"));
    }
    let bytes = std::fs::read(&real).map_err(|error| error.to_string())?;
    let extension = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        return Err(format!("{path} is not a PNG or WebP"));
    };
    let sha256 = hex(&Sha256::digest(&bytes));
    let logo = Logo {
        path: Logo::path_for(&sha256, extension),
        sha256,
        size: bytes.len() as u64,
    };
    Ok(Some((logo, bytes)))
}

/// 文件名照清单算是给哪一种系统的；对不上的不收。
fn target_of(
    name: &str,
    id: &str,
    version: &str,
    targets: &[Target],
) -> Result<Option<String>, String> {
    if targets.is_empty() {
        return (name == archive::file_name(id, version, None))
            .then_some(None)
            .ok_or_else(|| format!("{name} should be {}", archive::file_name(id, version, None)));
    }
    targets
        .iter()
        .find(|target| name == archive::file_name(id, version, Some(**target)))
        .map(|target| Some(target.as_str().to_string()))
        .ok_or_else(|| format!("{name} does not match {id} {version} for any of its targets"))
}

/// 照清单和解开的文件夹写一条（还没有文件）。
fn entry_of(
    id: &str,
    version: &str,
    manifest: &Manifest,
    folder: &Path,
    origin: &str,
    official: bool,
) -> Entry {
    Entry {
        id: id.to_string(),
        version: version.to_string(),
        name: manifest.name.clone(),
        summary: manifest.summary.clone(),
        origin: origin.to_string(),
        official,
        kind: Some(manifest.kind.as_str().to_string()),
        icon: manifest.icon.clone(),
        logo: None,
        provides: crate::provides::of(manifest, folder),
        capabilities: manifest
            .process
            .iter()
            .flat_map(|process| process.capabilities.iter().map(|c| c.as_str().to_string()))
            .collect(),
        provider_key: manifest
            .provider_key
            .as_ref()
            .map(|wanted| wanted.catalog.clone()),
        hosted: manifest
            .drivers
            .iter()
            .filter(|driver| !driver.hosted.is_empty())
            .map(|driver| (driver.name.clone(), driver.hosted.clone()))
            .collect(),
        depends: manifest.depends.iter().map(ToString::to_string).collect(),
        recommends: manifest
            .recommends
            .iter()
            .map(ToString::to_string)
            .collect(),
        author: manifest.author.clone(),
        upstream: manifest.upstream.clone(),
        license: manifest.license.clone(),
        // 最低要的 Miyu（施工 FX-7）：清单读成的样子里没有这一格，照原文另取（[`read_package`]）。
        miyu: None,
        systems: manifest
            .systems
            .iter()
            .map(|system| system.as_str().to_string())
            .collect(),
        installed: None,
        // 上线的时刻、下载次数（施工 DL-1）：收录时还没有，生成索引的那一步照上一份、GitHub 填（施工 DL-2）。
        published: None,
        downloads: None,
        downloads_week: None,
        tools: crate::tools::of(manifest, folder),
        files: Vec::new(),
    }
}
