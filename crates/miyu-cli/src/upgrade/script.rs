//! 安装脚本装在家目录的怎么升、怎么回退（施工 RL-4；UP-8 起照版本目录：`internal/blueprint/cli/upgrade.md`「怎么走」第 7～9 条）。
//!
//! 升：找到要升到的发布、核对过（`found.rs`），在 `releases/.miyu-upgrade/` 下载、对 SHA-256、解开、查一遍、跑新的 `miyu --version`，
//! 都过了才挪成 `releases/<新版本>/`、把 `current` 换过去；留新版和换之前 `current` 指的那一版，更旧的删掉（跑着的这一份不删，删不掉
//! 的留到下一次）。哪一步没成都不动 `current`。程序不在版本目录里的（rc.5 的安装脚本平铺在 `~/.local/lib/miyu/` 下）不升，请重跑
//! 安装脚本（发版前不做旧兼容）。
//!
//! 回退（`--rollback`）：`current` 指回 `releases/` 里比现在旧的最新一版；没有的说清楚。只给安装脚本装的。

use std::fs;
use std::io;
use std::path::Path;

use miyu_store::releases::{RELEASES, top_of};

use super::flow::{ARCHIVE_LIMIT, World, confirmed};
use super::found::{self, Verified};
use super::marker::{Bundle, Channel};
use super::plan::{self, Version};
use super::releases::{self, STAGE};
use super::{Said, Step, Upgrade, swap};

/// 升：照 `bundle` 挑终端版、只有核心的压缩包。`dir` 是程序所在的目录（`releases/<现在的版本>/`）。
pub(crate) fn run(args: &Upgrade, world: &mut World<'_>, dir: &Path, bundle: Bundle) -> Said {
    let Some(top) = top_of(&world.exe) else {
        return Said::FlatLayout;
    };
    releases::tidy(&top);
    let verified = match found::verified(args, world) {
        Ok(Some(verified)) => verified,
        Ok(None) => return Said::UpToDate(world.current.to_string()),
        Err(said) => return said,
    };
    let Some(target) = world.target else {
        return Said::UnknownSystem(found::download_page());
    };
    let name = plan::archive_name(&verified.release.version, target, bundle);
    if plan::hash_of(&verified.sums, &name).is_none() {
        return Said::MissingAsset(format!("SHA256SUMS: {name}"));
    }
    // 清单、签名核对过了才问（施工 UP-4）：问的是一个真能升的版本；压缩包几十 MB，答了升再下。
    if let Some(said) = confirmed(args, world, &verified.release.version) {
        return said;
    }
    let shelf = top.join(RELEASES);
    let stage = shelf.join(STAGE);
    match fs::create_dir(&stage) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            return Said::NotWritable(shelf);
        }
        Err(error) => return Said::Failed("stage".to_string(), error.to_string()),
    }
    let inner = plan::archive_top(&verified.release.version, target, bundle);
    let said = staged(
        world,
        (&top, dir, &stage),
        &verified,
        (&name, &inner),
        bundle,
    );
    if fs::remove_dir_all(&stage).is_err() {
        // 删不掉的下一次开头再删（`releases::tidy`）。
    }
    said
}

/// 有了暂存目录以后的几步：下载、对哈希、解开、查、挪成版本目录、换 `current`、删旧的。暂存由调用的一方删。
fn staged(
    world: &mut World<'_>,
    (top, running, stage): (&Path, &Path, &Path),
    verified: &Verified,
    (name, inner): (&str, &str),
    bundle: Bundle,
) -> Said {
    let version = verified.release.version.to_string();
    (world.step)(Step::Downloading(name.to_string()));
    let bytes = match found::fetch_checked(world, verified, name, ARCHIVE_LIMIT) {
        Ok(bytes) => bytes,
        Err(said) => return said,
    };
    (world.step)(Step::Checking);
    let file = stage.join(name);
    if let Err(error) = fs::write(&file, &bytes) {
        return Said::Failed("write".to_string(), error.to_string());
    }
    let unpacked = stage.join("unpacked");
    if let Err(why) = swap::unpack(&file, &unpacked) {
        return Said::Failed("unpack".to_string(), why);
    }
    let unpacked = unpacked.join(inner);
    let missing = swap::missing(&unpacked, world.exe_suffix, bundle);
    if !missing.is_empty() {
        return Said::BadPackage(missing);
    }
    let expected = format!("miyu {version}");
    match (world.version_of)(&unpacked.join(format!("miyu{}", world.exe_suffix))) {
        Ok(said) if said.trim() == expected => {}
        Ok(said) => {
            return Said::WrongVersion {
                expected,
                said: said.trim().to_string(),
            };
        }
        Err(why) => return Said::Failed("run".to_string(), why),
    }
    (world.step)(Step::Replacing);
    let before = releases::current(top);
    let placed = match releases::place(top, &unpacked, &version, running) {
        Ok(placed) => placed,
        Err(error) => return Said::Failed("place".to_string(), error.to_string()),
    };
    if let Err(error) = (world.point)(top, &version) {
        // `current` 没换：新放的这一版不留。
        if fs::remove_dir_all(&placed).is_err() {
            // 留着，下一次升到这一版时先删。
        }
        return Said::Failed("current".to_string(), error.to_string());
    }
    let mut keep = vec![version.as_str()];
    keep.extend(before.as_deref());
    let left = releases::prune(top, &keep, running);
    Said::Upgraded {
        from: world.current.to_string(),
        to: version,
        left: left.into_iter().next(),
    }
}

/// 回退：只给安装脚本装的（`channel` 是标记写的）。
pub(crate) fn rollback(world: &mut World<'_>, channel: Option<Channel>) -> Said {
    if channel != Some(Channel::Script) {
        return Said::NoRollback;
    }
    let Some(top) = top_of(&world.exe) else {
        return Said::FlatLayout;
    };
    let now = releases::current(&top)
        .and_then(|name| Version::parse(&name))
        .unwrap_or_else(|| world.current.clone());
    let Some(previous) = releases::previous(&top, &now) else {
        return Said::NoPrevious(now.to_string());
    };
    match (world.point)(&top, &previous.to_string()) {
        Ok(()) => Said::RolledBack {
            from: now.to_string(),
            to: previous.to_string(),
        },
        Err(error) => Said::Failed("current".to_string(), error.to_string()),
    }
}
