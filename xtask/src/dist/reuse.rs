//! 整机打包复用已发布的 `.miyu` 组件包（施工 IR-6，设计 `74-组件独立发版.md` IR7）。
//!
//! 传 `--reuse-miyu <目录>` 时，对目录里存在对应目标平台 `.miyu` 包的组件（`tui`、`webui`），
//! 直接解包并校验清单中的 `id`、`version`、最低核心版本（`miyu`）与必需文件（`bin/<程序>`、`LICENSE`、`THIRD-PARTY-LICENSES.txt`），
//! 跳过从源码重新编译，直接拼入整机发行包与系统零件包。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

use super::heads_build::Web;
use super::layout::remove;
use super::{TUI_PROGRAM, WEB_PROGRAM, say};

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
    say(&format!("复用已发布的 tui 组件包：{}", archive.display()));
    let stage = work.join("heads").join("tui-reused");
    let binary = unpack_and_verify(&archive, &stage, "tui", core_version, TUI_PROGRAM)?;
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
    say(&format!("复用已发布的 webui 组件包：{}", archive.display()));
    let stage = work.join("heads").join("webui-reused");
    let binary = unpack_and_verify(&archive, &stage, "webui", core_version, WEB_PROGRAM)?;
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

/// 解开 `.miyu`（ZIP）到 `dest`，并核对清单 `id`、`version`、最低核心版本和必需文件。
fn unpack_and_verify(
    archive: &Path,
    dest: &Path,
    expected_id: &str,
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
    verify_manifest(archive, &manifest, expected_id, core_version)?;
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

/// 校验 `.miyu` 清单里的 `id`、`version` 与最低核心版本 `miyu`。
fn verify_manifest(
    archive: &Path,
    manifest: &str,
    expected_id: &str,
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
mod tests {
    use std::io::Write;

    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("xtask-reuse-{name}-{}", std::process::id()));
            if dir.exists() {
                fs::remove_dir_all(&dir).expect("清得掉");
            }
            fs::create_dir_all(&dir).expect("建得了");
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("临时目录没删掉：{error}");
            }
        }
    }

    fn make_miyu(path: &Path, files: &[(&str, &[u8])]) {
        let file = fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, bytes) in files {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn valid_miyu_packages_are_unpacked_and_verified() {
        let scratch = Scratch::new("ok");
        let pool = scratch.0.join("pool");
        let work = scratch.0.join("work");
        fs::create_dir_all(&pool).unwrap();
        let exe = std::env::consts::EXE_SUFFIX;
        let tui_bin = format!("bin/miyu-tui{exe}");
        let web_bin = format!("bin/miyu-web{exe}");
        make_miyu(
            &pool.join("tui-2026.12.5-linux-x86_64.miyu"),
            &[
                (
                    "package.toml",
                    b"[package]\nid = \"tui\"\nversion = \"2026.12.5\"\nmiyu = \"2026.12.0\"\n",
                ),
                ("LICENSE", b"agpl"),
                ("THIRD-PARTY-LICENSES.txt", b"tui notices"),
                (&tui_bin, b"binary"),
            ],
        );
        make_miyu(
            &pool.join("webui-2026.12.3-linux-x86_64.miyu"),
            &[
                (
                    "webui/package.toml",
                    b"[package]\nid = \"webui\"\nversion = \"2026.12.3\"\nmiyu = \"2026.12.0\"\n",
                ),
                ("webui/LICENSE", b"agpl"),
                ("webui/THIRD-PARTY-LICENSES.txt", b"web notices"),
                ("webui/pages/index.html", b"<html></html>"),
                (&format!("webui/{web_bin}"), b"webbin"),
            ],
        );
        let tui = try_tui(&pool, &work, "linux-x86_64", "2026.12.0")
            .unwrap()
            .expect("找到 tui");
        assert!(tui.binary.is_file());
        assert_eq!(tui.notices, "tui notices");
        assert!(
            tui.package_files
                .iter()
                .all(|(_, rel)| !rel.starts_with("bin")),
            "packages/tui 不含 bin/"
        );
        let web = try_web(&pool, &work, "linux-x86_64", "2026.12.0")
            .unwrap()
            .expect("找到 webui");
        assert!(web.binary.is_file());
        assert!(web.stage.join("pages/index.html").is_file());
    }

    #[test]
    fn incompatible_core_floor_or_wrong_id_is_rejected() {
        let scratch = Scratch::new("bad");
        let pool = scratch.0.join("pool");
        let work = scratch.0.join("work");
        fs::create_dir_all(&pool).unwrap();
        let exe = std::env::consts::EXE_SUFFIX;
        let tui_bin = format!("bin/miyu-tui{exe}");
        make_miyu(
            &pool.join("tui-2026.13.0-linux-x86_64.miyu"),
            &[
                (
                    "package.toml",
                    b"[package]\nid = \"tui\"\nversion = \"2026.13.0\"\nmiyu = \"2027.1.0\"\n",
                ),
                ("LICENSE", b"agpl"),
                ("THIRD-PARTY-LICENSES.txt", b"notices"),
                (&tui_bin, b"binary"),
            ],
        );
        let err = try_tui(&pool, &work, "linux-x86_64", "2026.12.0")
            .err()
            .expect("核心版本不够应拒绝");
        assert!(
            err.contains("2027.1.0") && err.contains("2026.12.0"),
            "{err}"
        );
    }
}
