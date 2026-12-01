//! 桌面版的软件内升级（施工 UP-7，打包施工单 v2 第三节「Windows 的 msi」「macOS 的 dmg」）：托盘的「检查更新…」（托盘 AP-26）点了
//! 升级以后跑的就是这里。不用 `tauri-plugin-updater`：它要挂在 Tauri 应用上、要另一把 minisign 的钥匙、macOS 只认 `.app.tar.gz`；
//! 这里照 `miyu upgrade` 现成的订阅、`SHA256SUMS` 签名、哈希那一套，只从 Tauri 的源码里抄两处做法：Windows 交给 `msiexec`、自己马上
//! 退出；macOS 在同一块盘上暂存，两次改名换掉 `.app`。
//!
//! 文件名照打包施工单 v2 第一节第 2 条：`miyu-agent-desktop-<版本>-windows-x86_64.msi`（只有一个，三种语言的安装界面做成内嵌的
//! 语言转换，`msiexec` 照用户的界面语言自动挑，施工 RL-18）、`miyu-agent-desktop-<版本>-macos-aarch64.dmg`。

pub(crate) mod macos;
pub(crate) mod windows;

use std::fs;
use std::path::{Path, PathBuf};

use super::flow::{ARCHIVE_LIMIT, World, confirmed};
use super::found::{self, Verified};
use super::{Said, Step, Upgrade};

/// 桌面版的包名。
const PACKAGE: &str = "miyu-agent-desktop";

/// 找要升到的发布、清单里有这个文件、问一句：都过了交回核对过的发布和文件名。
///
/// # Errors
///
/// 已是最新、哪一样不对、答不升：要说的那一句。
pub(crate) fn chosen(
    args: &Upgrade,
    world: &mut World<'_>,
    name: impl Fn(&str) -> String,
) -> Result<(Verified, String), Said> {
    let verified = match found::verified(args, world)? {
        Some(verified) => verified,
        None => return Err(Said::UpToDate(world.current.to_string())),
    };
    let name = name(&verified.release.version.to_string());
    if super::plan::hash_of(&verified.sums, &name).is_none() {
        return Err(Said::MissingAsset(format!("SHA256SUMS: {name}")));
    }
    if let Some(said) = confirmed(args, world, &verified.release.version) {
        return Err(said);
    }
    Ok((verified, name))
}

/// 下载这个文件、对 SHA-256，写进系统临时目录下的 `miyu-upgrade-<版本>/`：交回写下的文件。
///
/// # Errors
///
/// 没拿到、对不上、写不进。
pub(crate) fn downloaded(
    world: &mut World<'_>,
    verified: &Verified,
    name: &str,
) -> Result<PathBuf, Said> {
    let failed = |error: std::io::Error| Said::Failed("stage".to_string(), error.to_string());
    let stage = world
        .temp
        .join(format!("miyu-upgrade-{}", verified.release.version));
    fs::create_dir_all(&stage).map_err(failed)?;
    (world.step)(Step::Downloading(name.to_string()));
    let bytes = found::fetch_checked(world, verified, name, ARCHIVE_LIMIT)?;
    let file = stage.join(name);
    fs::write(&file, bytes).map_err(failed)?;
    Ok(file)
}

/// 删掉一个目录：删不掉的留着，在系统的临时目录里不碍事。
pub(crate) fn remove(dir: &Path) {
    if fs::remove_dir_all(dir).is_err() {
        // 留着。
    }
}
