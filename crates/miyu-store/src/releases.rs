//! 安装脚本装在家目录的版本目录（施工 UP-8，2026-11-30 项目主人定，照 Codex standalone 的做法）：
//!
//! - Linux、macOS：`~/.local/lib/miyu/releases/<版本>/` 是一整份压缩包（自带 `resources/`），`~/.local/lib/miyu/current` 是指向
//!   `releases/<版本>` 的相对链接，命令入口 `~/.local/bin/miyu` 链到 `current/miyu`；
//! - Windows：`%LOCALAPPDATA%\Programs\Miyu\releases\<版本>\`，`current` 是目录联接，`PATH` 写 `…\Miyu\current`；
//! - 安装标记 `install.toml` 在顶层（`~/.local/lib/miyu/install.toml`），不进 `releases/`。
//!
//! 程序的真实位置（[`crate::env::Env::exe`]，顺着链接找到的本体）在 `releases/<版本>/` 里；资源照它旁边找（每一版自带一份），
//! 写进服务文件、交给包的程序的「主程序在哪」用稳定的入口 [`stable`]：升级、回退只换 `current`，它们跟着走。

use std::path::{Path, PathBuf};

/// 版本目录的上一级。
pub const RELEASES: &str = "releases";

/// 指向当前版本的链接（Windows 上是目录联接）。
pub const CURRENT: &str = "current";

/// `exe`（真实位置）在 `<顶层>/releases/<版本>/` 里的，交回顶层；别的（系统包、安装包、手工解开的）没有。
pub fn top_of(exe: &Path) -> Option<PathBuf> {
    let version_dir = exe.parent()?;
    let releases = version_dir.parent()?;
    (releases.file_name()? == RELEASES).then(|| releases.parent().map(Path::to_path_buf))?
}

/// 稳定的入口：在版本目录里的 `exe` 换成 `<顶层>/current/<程序名>`，别的照原样。
pub fn stable(exe: &Path) -> PathBuf {
    match (top_of(exe), exe.file_name()) {
        (Some(top), Some(name)) => top.join(CURRENT).join(name),
        _ => exe.to_path_buf(),
    }
}

#[cfg(test)]
mod tests;
