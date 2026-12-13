//! 查桌面版暂存目录、托盘的零件包（施工 RL-8，样子见 `dist/applet.rs` 的说明）。
//!
//! - 暂存目录 `desktop-<系统>/`：核心的程序、`miyu-web`、`miyu-applet` 都在、能跑（Windows 上不要 VC++ 运行库，macOS 上是链式
//!   修正）；macOS、Windows 的另有终端（`miyu-tui`、`packages/tui/`、`licenses/miyu-tui/`，主人 2026-11-30 晚定），Linux 的没有；
//!   `resources/` 照仓库登记的逐项比，网页的包文件夹齐、不带 `bin/`；许可证齐，核心那一份和仓库的一字不差；跑 `miyu --version`、隔离的数据根里 `miyu check`，`miyu-applet --version` 报这一版。
//! - 托盘的零件包 `miyu-applet-<版本>-linux-<架构>.tar.gz`：一层同名目录，里面正好是那几样（`applet::part_files`），程序能跑、
//!   报这一版，桌面文件填好了。

use std::fs;
use std::path::{Path, PathBuf};

use super::super::archive::{slashed, walk};
use super::super::fetch::tracked;
use super::super::{APPLET_PROGRAM, TUI_PROGRAM, applet};
use super::{
    desktop_programs, isolated, programs, resources_match, runnable, runs, settle, top, unpack,
};

/// macOS、Windows 的桌面版里终端的包文件夹该有的几样（同终端版）。
const TUI_NEEDED: [&str; 3] = [
    "packages/tui/package.toml",
    "packages/tui/LICENSE",
    "packages/tui/THIRD-PARTY-LICENSES.txt",
];

/// 网页的包文件夹里该有的几样。
const WEB_NEEDED: [&str; 4] = [
    "packages/webui/package.toml",
    "packages/webui/LICENSE",
    "packages/webui/THIRD-PARTY-LICENSES.txt",
    "packages/webui/pages/index.html",
];

/// 查暂存目录 `dir`，再跑里面的程序。跑程序用的数据根在它旁边，查完删掉。
///
/// # Errors
///
/// 仓库里登记的文件列不出来、目录走不了。
pub(super) fn stage(
    root: &Path,
    dir: &Path,
    version: &str,
    target: &str,
) -> Result<Vec<String>, String> {
    let resources = tracked(root, "resources")?;
    let licenses = tracked(root, "LICENSES")?;
    let mut problems = contents(root, dir, target, &resources, &licenses)?;
    if !problems.is_empty() {
        return Ok(problems);
    }
    let home = dir.with_file_name(format!(
        "{}.home",
        dir.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    ));
    settle::remove_settled(&home)?;
    problems.extend(runs(dir, &home, version));
    problems.extend(says_version(
        &dir.join(format!("{APPLET_PROGRAM}{}", std::env::consts::EXE_SUFFIX)),
        &home,
    ));
    settle::remove_settled(&home)?;
    Ok(problems)
}

/// 照仓库比暂存目录 `dir` 里的东西，不跑程序。`resources`、`licenses` 是仓库里登记了的 `resources/…`、`LICENSES/…`。
pub(in crate::dist) fn contents(
    root: &Path,
    dir: &Path,
    target: &str,
    resources: &[PathBuf],
    licenses: &[PathBuf],
) -> Result<Vec<String>, String> {
    let expected = format!("desktop-{target}");
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut problems = Vec::new();
    if name != expected {
        problems.push(format!("暂存目录叫 {name}，这一种该叫 {expected}"));
    }
    problems.extend(programs(dir, &desktop_programs(target), target));
    let exe = if target.starts_with("windows") {
        ".exe"
    } else {
        ""
    };
    let tui = applet::desktop_has_tui(target);
    if !tui && dir.join(format!("{TUI_PROGRAM}{exe}")).exists() {
        problems.push(format!(
            "Linux 的桌面版不该带 {TUI_PROGRAM}{exe}：它在终端版里"
        ));
    }
    let shipped = dir.join("resources");
    let heads: &[&str] = match tui {
        true => &["packages/webui/", "packages/tui/"],
        false => &["packages/webui/"],
    };
    problems.extend(resources_match(root, &shipped, resources, heads)?);
    let tui_needed: &[&str] = match tui {
        true => &TUI_NEEDED,
        false => &[],
    };
    for file in WEB_NEEDED.iter().chain(tui_needed) {
        if !shipped.join(file).is_file() {
            problems.push(format!("少了 resources/{file}"));
        }
    }
    if shipped.join("packages/webui/bin").exists() {
        problems.push("resources/packages/webui/bin/ 不该有：网页的程序放在 miyu 旁边".to_string());
    }
    let core = dir.join("licenses/miyu");
    let mut same = vec![
        ("LICENSE".to_string(), root.join("LICENSE")),
        (
            "THIRD-PARTY-LICENSES.txt".to_string(),
            root.join("THIRD-PARTY-LICENSES.txt"),
        ),
    ];
    same.extend(licenses.iter().map(|file| (slashed(file), root.join(file))));
    for (inside, from_repo) in same {
        if fs::read(core.join(&inside)).ok() != fs::read(&from_repo).ok() {
            problems.push(format!("licenses/miyu/{inside} 和仓库的不一样，或者没有"));
        }
    }
    let mut parts = vec!["miyu-web", APPLET_PROGRAM];
    if tui {
        parts.push(TUI_PROGRAM);
    }
    for part in parts {
        for file in ["LICENSE", "THIRD-PARTY-LICENSES.txt"] {
            let path = dir.join("licenses").join(part).join(file);
            if !fs::metadata(&path).is_ok_and(|meta| meta.len() > 0) {
                problems.push(format!("少了 licenses/{part}/{file}（或者是空的）"));
            }
        }
    }
    Ok(problems)
}

/// 查托盘的零件包 `archive`：解到旁边，查完删掉。
///
/// # Errors
///
/// 解不开、目录走不了。
pub(super) fn applet_part(
    archive: &Path,
    version: &str,
    target: &str,
) -> Result<Vec<String>, String> {
    let stem = applet::part_name(version, target);
    let work = archive.with_file_name(format!("{stem}.check"));
    settle::remove_settled(&work)?;
    super::super::layout::make_dir(&work)?;
    let found = unpack(archive, &work).and_then(|()| {
        let mut problems = top(&work, &stem)?;
        if problems.is_empty() {
            let dir = work.join(&stem);
            problems.extend(part_contents(&dir)?);
            if problems.is_empty() {
                problems.extend(says_version(
                    &dir.join("bin").join(APPLET_PROGRAM),
                    &work.join("home"),
                ));
            }
        }
        Ok(problems)
    });
    settle::remove_settled(&work)?;
    found
}

/// 托盘零件包解开的那一层 `dir`：正好是那几样，程序能跑，桌面文件填好了。
pub(in crate::dist) fn part_contents(dir: &Path) -> Result<Vec<String>, String> {
    let mut entries = Vec::new();
    walk(dir, Path::new(""), &mut entries)?;
    let files: Vec<String> = entries
        .iter()
        .filter(|(_, source)| source.is_some())
        .map(|(inside, _)| slashed(inside).replace('\\', "/"))
        .collect();
    let wanted = applet::part_files();
    let mut problems = Vec::new();
    if files != wanted {
        problems.push(format!(
            "托盘的零件包该正好是 {wanted:?}，解出来的是 {files:?}"
        ));
    }
    let bin = dir.join("bin").join(APPLET_PROGRAM);
    if bin.is_file() && !runnable(&bin) {
        problems.push(format!("bin/{APPLET_PROGRAM} 不能跑（没有执行位）"));
    }
    let entry =
        fs::read_to_string(dir.join(format!("share/applications/{APPLET_PROGRAM}.desktop")))
            .unwrap_or_default();
    if entry.contains("{{") || !entry.contains(&format!("\nExec={APPLET_PROGRAM}\n")) {
        problems.push(format!(
            "{APPLET_PROGRAM}.desktop 没填好（该有 Exec={APPLET_PROGRAM}、不剩 {{{{…}}}}）"
        ));
    }
    Ok(problems)
}

/// 跑 `program --version`（数据根指到 `home`，别的 `MIYU_` 变量去掉），要报 `miyu-applet <有效版本号>`。
/// 自 IR-0 起托盘可独立版本号（演练 `-rc.N` 亦不再改写其版本），故不再强制与核心版本相同。
fn says_version(program: &Path, home: &Path) -> Vec<String> {
    match isolated(program, home).arg("--version").output() {
        Ok(done) if done.status.success() => {
            let said = String::from_utf8_lossy(&done.stdout).trim().to_string();
            match valid_applet_version(&said) {
                true => Vec::new(),
                false => vec![format!(
                    "{APPLET_PROGRAM} --version 报的是「{said}」，该是 {APPLET_PROGRAM} <版本号>"
                )],
            }
        }
        Ok(done) => vec![format!(
            "{APPLET_PROGRAM} --version 没成功（{}）：{}",
            done.status,
            String::from_utf8_lossy(&done.stderr).trim()
        )],
        Err(error) => vec![format!("{APPLET_PROGRAM} 起不来（{error}）")],
    }
}

/// 托盘 `--version` 输出须形如 `miyu-applet <数字开头的有效版本号>`。
fn valid_applet_version(said: &str) -> bool {
    let Some(ver) = said.strip_prefix(&format!("{APPLET_PROGRAM} ")) else {
        return false;
    };
    let Some(base) = ver.split('-').next() else {
        return false;
    };
    let mut parts = base.split('.');
    let three = parts
        .next()
        .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && parts
            .next()
            .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && parts
            .next()
            .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && parts.next().is_none();
    three && !ver.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applet_version_accepts_independent_semver_and_rejects_garbage() {
        assert!(valid_applet_version("miyu-applet 2026.12.0"));
        assert!(valid_applet_version("miyu-applet 2026.12.1-rc.2"));
        assert!(!valid_applet_version("miyu-applet "));
        assert!(!valid_applet_version("miyu-applet dev"));
        assert!(!valid_applet_version("other 2026.12.0"));
    }
}
