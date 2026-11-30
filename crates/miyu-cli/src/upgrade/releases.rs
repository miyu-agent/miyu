//! 安装脚本装在家目录的版本目录怎么换（施工 UP-8，2026-11-30 项目主人定，照 Codex standalone 的做法；布局见
//! `miyu_store::releases`）：新版整份解进 `releases/<版本>/`，核对完把 `current` 换过去，留现在这一版和换之前的那一版，更旧的
//! 删掉；`--rollback` 把 `current` 指回上一版。换 `current` 失败的什么都不动。
//!
//! `current` 怎么换：Unix 上在旁边建一个临时的相对链接，再改名盖过去（一步换好，中间没有「没有 current」的时候）；Windows 上
//! `current` 是目录联接，先只拆联接本身（`fs::remove_dir`，不进联接里面删），再用 `cmd /C mklink /J` 建（工作区禁止 `unsafe`，
//! 标准库没有建联接的接口）。安装脚本照同一个布局装（核心 RL-11）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use miyu_store::releases::{CURRENT, RELEASES};

use super::plan::Version;

/// 新版解开时的暂存，在 `releases/` 里（和装着的同一块盘，挪成 `releases/<版本>` 只是改名）。
pub(crate) const STAGE: &str = ".miyu-upgrade";

/// Unix 上换 `current` 时临时的那个链接。
#[cfg(unix)]
const NEXT: &str = ".current-next";

/// `current` 现在指着哪一版：读链接（联接）指向的最后一节。没有、读不了的没有。
pub(crate) fn current(top: &Path) -> Option<String> {
    let target = fs::read_link(top.join(CURRENT)).ok()?;
    target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// 删掉上次留下的暂存。删不掉的留着。
pub(crate) fn tidy(top: &Path) {
    let stage = top.join(RELEASES).join(STAGE);
    if stage.exists() && fs::remove_dir_all(&stage).is_err() {
        // 留到下一次。
    }
}

/// 把解开、核对过的 `unpacked` 挪成 `releases/<version>`。已经有这一版的（回退以后又升回来、上次没换成留下的）先删掉；它正是
/// 跑着的这一份（`running`）的不动，报错。
///
/// # Errors
///
/// 删不掉、挪不过去；要换的正是跑着的这一份。
pub(crate) fn place(
    top: &Path,
    unpacked: &Path,
    version: &str,
    running: &Path,
) -> io::Result<PathBuf> {
    let target = top.join(RELEASES).join(version);
    if target.exists() {
        if same(&target, running) {
            return Err(io::Error::other(format!(
                "{} is the running version",
                target.display()
            )));
        }
        fs::remove_dir_all(&target)?;
    }
    fs::rename(unpacked, &target)?;
    Ok(target)
}

/// 让 `current` 指向 `releases/<version>`。
///
/// # Errors
///
/// 建不了链接（联接）、盖不过去。
#[cfg(unix)]
pub(crate) fn point(top: &Path, version: &str) -> io::Result<()> {
    let next = top.join(NEXT);
    match fs::remove_file(&next) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::os::unix::fs::symlink(Path::new(RELEASES).join(version), &next)?;
    fs::rename(&next, top.join(CURRENT))
}

/// 同上，Windows：先只拆联接，再建。
///
/// # Errors
///
/// 拆不了、建不了。
#[cfg(windows)]
pub(crate) fn point(top: &Path, version: &str) -> io::Result<()> {
    let link = top.join(CURRENT);
    if fs::symlink_metadata(&link).is_ok() {
        // 只删联接本身：`remove_dir` 在联接上删的是这个重解析点，不进里面。
        fs::remove_dir(&link)?;
    }
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(top.join(RELEASES).join(version))
        .output()?;
    match made.status.success() {
        true => Ok(()),
        false => Err(io::Error::other(
            String::from_utf8_lossy(&made.stderr).trim().to_string(),
        )),
    }
}

/// 只留 `keep` 里的几版，别的版本目录删掉；跑着的这一份（`running`）所在的不删。交回删不掉的（Windows 上被占着的），下一次再删。
pub(crate) fn prune(top: &Path, keep: &[&str], running: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(top.join(RELEASES)) else {
        return Vec::new();
    };
    let mut left = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == STAGE || keep.contains(&name.as_str()) || same(&path, running) {
            continue;
        }
        if !path.is_dir() {
            continue;
        }
        if fs::remove_dir_all(&path).is_err() {
            left.push(path);
        }
    }
    left.sort();
    left
}

/// 回退到哪一版：`releases/` 里比 `now` 旧的版本里最新的那一个。认不出版本号的目录不算。
pub(crate) fn previous(top: &Path, now: &Version) -> Option<Version> {
    fs::read_dir(top.join(RELEASES))
        .ok()?
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Version::parse(&entry.file_name().to_string_lossy()))
        .filter(|version| version < now)
        .max()
}

/// 两个路径是不是同一个目录（照真实位置比）。
fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests;
