//! 整机打包复用已发布的 `.miyu` 组件包（施工 IR-6，设计 `74-组件独立发版.md` IR7）。
//!
//! 传 `--reuse-miyu <目录>` 时，对目录里存在对应目标平台 `.miyu` 包的组件（`tui`、`webui`），
//! 直接解包并校验清单中的 `id`、`version`、最低核心版本（`miyu`）与必需文件（`bin/<程序>`、`LICENSE`、`THIRD-PARTY-LICENSES.txt`），
//! 跳过从源码重新编译，直接拼入整机发行包与系统零件包。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use toml_edit::DocumentMut;

use super::heads_build::Web;
use super::layout::remove;
use super::{TUI_PROGRAM, WEB_PROGRAM, say};

/// 当前核心支持的协议版本（与 `miyu-config::package` 一致）。
const CORE_PROTOCOL: i64 = 1;

/// 从 `.miyu` 解包并校验通过的终端组件产物。
pub(super) struct ReusedTui {
    pub(super) binary: PathBuf,
    /// 包文件夹里的文件列表（源文件、在包文件夹里的相对路径，不含 `bin/`）。
    pub(super) package_files: Vec<(PathBuf, PathBuf)>,
    pub(super) notices: String,
}

/// 尝试在 `reuse_dir` 中查找并解包已发布的 `tui` `.miyu` 组件包。
pub(super) fn try_tui(
    reuse_dir: &Path,
    work: &Path,
    target: &str,
    core_version: &str,
) -> Result<Option<ReusedTui>, String> {
    let Some(archive) = find_miyu(reuse_dir, "tui", target)? else {
        return Ok(None);
    };
    verify_digest(reuse_dir, &archive)?;
    say(&format!("复用已发布的 tui 组件包：{}", archive.display()));
    let stage = work.join("heads").join("tui-reused");
    let binary = unpack_and_verify(&archive, &stage, "tui", target, core_version, TUI_PROGRAM)?;
    let notices = fs::read_to_string(stage.join("THIRD-PARTY-LICENSES.txt"))
        .map_err(|error| format!("读取 tui 第三方许可失败：{error}"))?;
    let mut package_files = Vec::new();
    collect_files(&stage, &stage, &mut package_files)?;
    // 终端版整机的 packages/tui/ 不含 bin/（可执行文件放在核心同级目录），与源码构建保持一致。
    package_files.retain(|(_, rel)| !rel.starts_with("bin"));
    Ok(Some(ReusedTui {
        binary,
        package_files,
        notices,
    }))
}

/// 尝试在 `reuse_dir` 中查找并解包已发布的 `webui` `.miyu` 组件包。
pub(super) fn try_web(
    reuse_dir: &Path,
    work: &Path,
    target: &str,
    core_version: &str,
) -> Result<Option<Web>, String> {
    let Some(archive) = find_miyu(reuse_dir, "webui", target)? else {
        return Ok(None);
    };
    verify_digest(reuse_dir, &archive)?;
    say(&format!("复用已发布的 webui 组件包：{}", archive.display()));
    let stage = work.join("heads").join("webui-reused");
    let binary = unpack_and_verify(&archive, &stage, "webui", target, core_version, WEB_PROGRAM)?;
    Ok(Some(Web { binary, stage }))
}

/// 在 `dir` 中查找唯一匹配的 `<id>-<版本>-<target>.miyu`（或 `<id>.miyu`）。
fn find_miyu(dir: &Path, id: &str, target: &str) -> Result<Option<PathBuf>, String> {
    let entries = fs::read_dir(dir).map_err(|error| format!("{}：{error}", dir.display()))?;
    let prefix = format!("{id}-");
    let suffix = format!("-{target}.miyu");
    let exact = format!("{id}.miyu");
    let mut matches = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == exact
            || (name.starts_with(&prefix)
                && name.ends_with(&suffix)
                && name.len() > prefix.len() + suffix.len())
        {
            matches.push(path);
        }
    }
    match matches.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one.clone())),
        _ => Err(format!(
            "{} 里匹配 {id} ({target}) 的 .miyu 包不止一份：{matches:?}",
            dir.display()
        )),
    }
}

/// 若复用目录下存在 `SHA256SUMS`，核对目标 `.miyu` 归档的 SHA-256 摘要是否与其一致。
fn verify_digest(dir: &Path, archive: &Path) -> Result<(), String> {
    let sums_path = dir.join("SHA256SUMS");
    if !sums_path.is_file() {
        return Ok(());
    }
    let file_name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("非法归档文件名：{}", archive.display()))?;
    let text = fs::read_to_string(&sums_path)
        .map_err(|error| format!("读不了 {}：{error}", sums_path.display()))?;
    let expected = text
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            (name == file_name).then(|| hash.to_ascii_lowercase())
        })
        .next()
        .ok_or_else(|| format!("{} 中缺少 {file_name} 的摘要记录", sums_path.display()))?;
    let bytes =
        fs::read(archive).map_err(|error| format!("读不了 {}：{error}", archive.display()))?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(format!(
            "{file_name} 的 SHA-256 摘要不匹配：期望 {expected}，实际 {actual}"
        ));
    }
    Ok(())
}

/// 计算字节切片的小写十六进制 SHA-256 摘要。
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// 解开 `.miyu`（ZIP）到 `dest`，并核对清单 `id`、`version`、标签/文件名版本、最低核心版本、协议范围和必需文件。
fn unpack_and_verify(
    archive: &Path,
    dest: &Path,
    expected_id: &str,
    target: &str,
    core_version: &str,
    program: &str,
) -> Result<PathBuf, String> {
    remove(dest)?;
    fs::create_dir_all(dest).map_err(|error| format!("{}：{error}", dest.display()))?;
    extract_zip(archive, dest)?;
    // 若归档顶层多包了一层目录（例如 `tui/package.toml`），剥掉这层目录。
    if !dest.join("package.toml").is_file() {
        let children: Vec<PathBuf> = fs::read_dir(dest)
            .map_err(|error| format!("{}：{error}", dest.display()))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        if let [only] = children.as_slice()
            && only.is_dir()
            && only.join("package.toml").is_file()
        {
            let tmp = dest.with_extension("lift");
            remove(&tmp)?;
            fs::rename(only, &tmp).map_err(|error| format!("提升顶层目录失败：{error}"))?;
            remove(dest)?;
            fs::rename(&tmp, dest).map_err(|error| format!("恢复解包目录失败：{error}"))?;
        }
    }
    let manifest_path = dest.join("package.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("{} 缺少 package.toml（{error}）", archive.display()))?;
    verify_manifest(archive, &manifest, expected_id, target, core_version)?;
    for required in ["LICENSE", "THIRD-PARTY-LICENSES.txt"] {
        if !dest.join(required).is_file() {
            return Err(format!("{} 缺少必需文件 {required}", archive.display()));
        }
    }
    let exe = std::env::consts::EXE_SUFFIX;
    let binary = dest.join("bin").join(format!("{program}{exe}"));
    if !binary.is_file() {
        return Err(format!(
            "{} 缺少可执行文件 bin/{program}{exe}",
            archive.display()
        ));
    }
    ensure_executable(&binary)?;
    Ok(binary)
}

/// 校验 `.miyu` 清单里的 `id`、`version`、文件名版本、最低核心版本 `miyu` 与 `protocol` 范围。
fn verify_manifest(
    archive: &Path,
    manifest: &str,
    expected_id: &str,
    target: &str,
    core_version: &str,
) -> Result<(), String> {
    let doc: DocumentMut = manifest.parse().map_err(|error| {
        format!(
            "{} 的 package.toml 不是有效 TOML：{error}",
            archive.display()
        )
    })?;
    let pkg = doc
        .get("package")
        .ok_or_else(|| format!("{} 的 package.toml 缺少 [package]", archive.display()))?;
    let id = pkg
        .get("id")
        .and_then(|item| item.as_str())
        .ok_or_else(|| format!("{} 的 package.toml 缺少 [package].id", archive.display()))?;
    if id != expected_id {
        return Err(format!(
            "{} 的 id 是 {id}，期望 {expected_id}",
            archive.display()
        ));
    }
    let version = pkg
        .get("version")
        .and_then(|item| item.as_str())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            format!(
                "{} 的 package.toml 缺少 [package].version",
                archive.display()
            )
        })?;
    if version.trim().is_empty() {
        return Err(format!("{} 的版本号为空", archive.display()));
    }
    verify_filename_version(archive, expected_id, target, version)?;
    verify_protocol(archive, pkg)?;
    if let Some(required) = miyu_config::package::wanted_miyu(manifest)
        && miyu_config::package::needs_newer(core_version, &required)
    {
        return Err(format!(
            "{}（{expected_id} {version}）要求核心 >= {required}，高于当前核心 {core_version}",
            archive.display()
        ));
    }
    Ok(())
}

/// 当归档名为 `<id>-<ver>-<target>.miyu` 时，核对文件名中的版本段与清单 `[package].version` 一致。
fn verify_filename_version(
    archive: &Path,
    expected_id: &str,
    target: &str,
    manifest_version: &str,
) -> Result<(), String> {
    let Some(name) = archive.file_name().and_then(|n| n.to_str()) else {
        return Ok(());
    };
    let prefix = format!("{expected_id}-");
    let suffix = format!("-{target}.miyu");
    if let Some(rest) = name
        .strip_prefix(&prefix)
        .and_then(|s| s.strip_suffix(&suffix))
        && rest != manifest_version
    {
        return Err(format!(
            "{name} 文件名版本是 {rest}，与清单 version = {manifest_version} 不一致"
        ));
    }
    Ok(())
}

/// 核对 `[package].protocol = [min, max]` 与当前核心协议版本 [`CORE_PROTOCOL`] 存在交集。
fn verify_protocol(archive: &Path, pkg: &toml_edit::Item) -> Result<(), String> {
    let Some(item) = pkg.get("protocol") else {
        return Ok(());
    };
    let Some(array) = item.as_array() else {
        return Err(format!(
            "{} 的 [package].protocol 不是数组",
            archive.display()
        ));
    };
    let bounds: Vec<i64> = array.iter().filter_map(|v| v.as_integer()).collect();
    let [min, max] = bounds.as_slice() else {
        return Err(format!(
            "{} 的 [package].protocol 需要包含两个整数 [min, max]",
            archive.display()
        ));
    };
    if min > max || CORE_PROTOCOL < *min || CORE_PROTOCOL > *max {
        return Err(format!(
            "{} 声明的协议范围 [{min}, {max}] 与当前核心协议 {CORE_PROTOCOL} 不兼容",
            archive.display()
        ));
    }
    Ok(())
}

/// 解压 ZIP 归档到 `dest`，拦截路径穿越。
fn extract_zip(archive: &Path, dest: &Path) -> Result<(), String> {
    let file =
        fs::File::open(archive).map_err(|error| format!("{}：{error}", archive.display()))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|error| format!("{}：{error}", archive.display()))?;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| format!("{}：{error}", archive.display()))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!(
                "{} 包含非法路径：{:?}",
                archive.display(),
                entry.name()
            ));
        };
        let target = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&target)
                .map_err(|error| format!("{}：{error}", target.display()))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("{}：{error}", parent.display()))?;
        }
        let mut out =
            fs::File::create(&target).map_err(|error| format!("{}：{error}", target.display()))?;
        io::copy(&mut entry, &mut out).map_err(|error| format!("{}：{error}", target.display()))?;
    }
    Ok(())
}

#[cfg(unix)]
fn ensure_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|error| format!("{}：{error}", path.display()))?
        .permissions();
    if perms.mode() & 0o111 == 0 {
        perms.set_mode(perms.mode() | 0o755);
        fs::set_permissions(path, perms).map_err(|error| format!("{}：{error}", path.display()))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn ensure_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|error| format!("{}：{error}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_files(root, &path, out)?;
        } else if path.is_file() {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            out.push((path, rel));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
