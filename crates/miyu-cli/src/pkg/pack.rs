//! `miyu pkg pack`（施工 G-1，设计 `37-软件源.md` 第二节第 4 条）：照装的那一套读清单，把包文件夹打成 `.miyu`，印文件名、
//! SHA-256、大小。不连核心：作者在自己的机器、CI 上打。清单写错的照界面语言说（施工 WD-6），字从资源目录读。
//! 旁边另写一份元数据文件 `<包文件名>.json`（施工 DL-4 D，`miyu_source::collect::meta`）：照软件源收录现读的那一套写，官方
//! 仓库的收录照它写索引、不下载包文件；打包模板把两样一起传进 Release。

use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::json;

use std::collections::BTreeMap;

use miyu_config::Words;
use miyu_config::package::{self, LOGO_MAX_BYTES, LOGO_MAX_SIDE, Target};
use miyu_source::archive;
use miyu_source::collect::meta;
use miyu_store::env::Env;
use miyu_store::human::Human;
use miyu_tool::picture::{Encoding, shrink_as};

use super::joined;
use crate::diagnostic::{self, Problem};
use crate::exit;
use crate::language::Language;
use crate::language::LogoWhy;
use crate::shown::say;

/// 要打的：哪个文件夹、打给哪一种系统、写到哪个目录。
pub(super) struct Wanted<'a> {
    pub(super) folder: &'a str,
    pub(super) target: Option<&'a str>,
    pub(super) out: Option<&'a str>,
}

/// 打一次，交回退出码：打好了印在 `out`（`json` 的印一串），不成的原因印在 `err`、退出码 1。
pub(super) fn pack(
    wanted: &Wanted<'_>,
    cwd: &Path,
    language: &Language,
    json: bool,
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> u8 {
    match packed(wanted, cwd, language) {
        Ok(((packed, shrunk), id, version, target, meta)) if json => {
            let shown = json!({
                "package": id,
                "version": version,
                "target": target.map(Target::as_str),
                "path": packed.path,
                "meta": meta,
                "sha256": packed.sha256,
                "size": packed.size,
                "logo_shrunk": shrunk.is_some(),
            });
            say(out, &shown.to_string());
            exit::OK
        }
        Ok(((packed, shrunk), .., meta)) => {
            if let Some(shrunk) = shrunk {
                say(out, &shrunk);
            }
            say(out, &language.packed(&packed.path.display().to_string()));
            say(out, &format!("SHA-256: {}", packed.sha256));
            say(out, &language.packed_size(packed.size));
            say(out, &language.packed_meta(&meta.display().to_string()));
            exit::OK
        }
        Err(problem) => {
            diagnostic::error(err, *language, &problem);
            exit::ERROR
        }
    }
}

/// 打好的（连同图标缩过的那一句）、编号、版本、系统、元数据文件在哪。
type Made = (
    (archive::Packed, Option<String>),
    String,
    String,
    Option<Target>,
    PathBuf,
);

/// 打包时换进去的文件（相对包文件夹）和图标缩过的那一句（施工 F-18 上）。
type Replaced = (BTreeMap<String, Vec<u8>>, Option<String>);

/// 打一个：不成的交回报错。
fn packed(wanted: &Wanted<'_>, cwd: &Path, language: &Language) -> Result<Made, Problem> {
    let mut folder = joined(cwd, wanted.folder);
    if folder.file_name().and_then(|name| name.to_str()) == Some("package.toml") {
        folder.pop();
    }
    let id = folder
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string();
    if !miyu_store::personas::valid(&id) {
        return Err(language.not_a_package_id(&id));
    }
    let text = std::fs::read_to_string(folder.join("package.toml"))
        .map_err(|_| language.unreadable(&folder.join("package.toml").display().to_string()))?;
    let manifest = package::read(&text).map_err(|problem| {
        let words = crate::ask::human(&Env::current(), language);
        language.cannot_pack(&manifest_problem(&words, &problem))
    })?;
    let version = manifest.version.ok_or_else(|| language.no_version())?;
    // 工具说明里不是各家都收的参数写法（施工 FX-10）：打包时就拦，不让它进软件源。
    if let Some(found) = miyu_tool::portable::scan(&folder).first() {
        let at = found
            .at
            .iter()
            .map(|at| if at.is_empty() { "/" } else { at.as_str() })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(language.tool_not_portable(&found.file, &at));
    }
    let target = target(&manifest.targets, wanted.target, language)?;
    let dir = wanted
        .out
        .map_or_else(|| cwd.to_path_buf(), |out| joined(cwd, out));
    std::fs::create_dir_all(&dir).map_err(|error| language.cannot_pack(&error.to_string()))?;
    let (replaced, shrunk) = logo(&folder, manifest.logo.as_deref(), language)?;
    let file = dir.join(archive::file_name(&id, &version, target));
    let packed = archive::pack_replacing(&folder, &id, &file, &replaced)
        .map_err(|error| language.cannot_pack(&error.to_string()))?;
    // 解开用的目录放在输出目录里、点开头，写完删掉；写不成的连包文件一起删，不留只有一半的产物。
    let scratch = dir.join(format!(
        ".{}.meta",
        archive::file_name(&id, &version, target)
    ));
    let meta = meta::write(&packed.path, &scratch);
    drop(std::fs::remove_dir_all(&scratch));
    let meta = meta.map_err(|why| {
        drop(std::fs::remove_file(&packed.path));
        language.cannot_pack(&why)
    })?;
    Ok(((packed, shrunk), id, version, target, meta))
}

/// 清单哪里不对：照界面语言说，和核心装包时说的是同一句（`package-problems/<代码>`），知道第几行的照 `package.toml:<行>`
/// 带上；字表读不到的照英文原话（施工 WD-6：原来一律把英文的 `line 2: … is not a known key` 接在「无法打包：」后面）。
fn manifest_problem(words: &Human, problem: &package::Problem) -> String {
    let said = Words::sentence(
        words,
        &format!("package-problems/{}", problem.code.as_str()),
        &[("detail", &problem.detail)],
    )
    .unwrap_or_else(|| problem.message.clone());
    match problem.line {
        Some(line) => format!("package.toml:{line}: {said}"),
        None => said,
    }
}

/// 包的图标（施工 F-18 上，`[package] logo`）：没写的什么都不换；在上限以内的照原样；超了的缩到上限以内（PNG 照 PNG、WebP
/// 照无损 WebP），交回要换进去的字节和给人看的那一句。不在、不是 PNG / WebP、缩不下去的打包失败。
fn logo(folder: &Path, logo: Option<&str>, language: &Language) -> Result<Replaced, Problem> {
    let Some(logo) = logo else {
        return Ok((BTreeMap::new(), None));
    };
    let bytes =
        std::fs::read(folder.join(logo)).map_err(|_| language.bad_logo(logo, LogoWhy::Missing))?;
    let encoding = match miyu_tool::picture::kind(&bytes) {
        Some("image/png") => Encoding::Png,
        Some("image/webp") => Encoding::WebP,
        _ => return Err(language.bad_logo(logo, LogoWhy::NotImage)),
    };
    let (width, height) = miyu_tool::picture::measure(&bytes)
        .ok_or_else(|| language.bad_logo(logo, LogoWhy::NotImage))?;
    if bytes.len() as u64 <= LOGO_MAX_BYTES && width <= LOGO_MAX_SIDE && height <= LOGO_MAX_SIDE {
        return Ok((BTreeMap::new(), None));
    }
    let shrunk = shrink_as(&bytes, (LOGO_MAX_BYTES, LOGO_MAX_SIDE), encoding)
        .ok_or_else(|| language.bad_logo(logo, LogoWhy::TooBig))?;
    let said = language.logo_shrunk(logo, (shrunk.width, shrunk.height, shrunk.bytes.len()));
    Ok((
        BTreeMap::from([(logo.to_string(), shrunk.bytes)]),
        Some(said),
    ))
}

/// 打给哪一种：清单没写 `targets` 的不许写 `--target`；写了的必须挑其中一种。
fn target(
    targets: &[Target],
    asked: Option<&str>,
    language: &Language,
) -> Result<Option<Target>, Problem> {
    let listed = || {
        targets
            .iter()
            .map(|target| target.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    match (targets.is_empty(), asked) {
        (true, None) => Ok(None),
        (true, Some(_)) => Err(language.no_targets()),
        (false, None) => Err(language.needs_target(&listed())),
        (false, Some(asked)) => Target::parse(asked)
            .filter(|target| targets.contains(target))
            .map(Some)
            .ok_or_else(|| language.not_listed_target(asked, &listed())),
    }
}

#[cfg(test)]
mod tests;
