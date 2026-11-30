//! macOS 的 dmg（施工 UP-7）：程序在 `<名字>.app/Contents/MacOS/` 里、不是 Homebrew 的 cask 装的，就是 dmg 拖进去的。
//!
//! 1. 下载 dmg、核对签名和哈希；`hdiutil attach -nobrowse -readonly -mountpoint <临时目录>`。
//! 2. 核对里面 `Miyu.app` 的 `Info.plist`（`CFBundleShortVersionString`，Tauri 写的可能去掉了预发布那一段，两种都认）和
//!    `Contents/MacOS/miyu --version`。
//! 3. 用 `ditto` 拷到 `.app` 旁边的 `.Miyu-upgrade/Miyu.app`：暂存和装着的在同一块盘上，换的时候只是改名。
//! 4. `hdiutil detach`；两次改名换掉（旧的挪进暂存，新的挪过去），第二次没成的把旧的挪回来；删掉暂存。
//!
//! 不提权（`upgrade.md` 第 7 条）：`.app` 所在的目录写不进的说清楚，让人去下载 dmg。Tauri 用 `renamex_np(RENAME_SWAP)` 一步交换，
//! 这里不用 `unsafe`，走两次改名。自己下载的 dmg 不带隔离标记，换上的 `.app` 不会被 Gatekeeper 拦（打包施工单 v2 第三节）。
//!
//! 不停核心、不停网页服务（2026-11-30 项目主人定 D-2）：提示怎么重启。新版的头下一次连核心时换掉旧核心（施工 HO-1）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::super::flow::World;
use super::super::found::Verified;
use super::super::marker;
use super::super::{Said, Step, Upgrade};
use super::{PACKAGE, chosen, downloaded, remove};

/// dmg 里的那一个 `.app`。
const APP: &str = "Miyu.app";

/// 暂存的目录名，在 `.app` 旁边。
const STAGE: &str = ".Miyu-upgrade";

/// 这一版的 dmg 的文件名。
pub(crate) fn dmg_name(version: &str) -> String {
    format!("{PACKAGE}-{version}-macos-aarch64.dmg")
}

/// 走一趟：找到、问、下、核对、换。
pub(crate) fn run(args: &Upgrade, world: &mut World<'_>) -> Said {
    let Some(app) = marker::app_of(&world.exe) else {
        return Said::Failed("locate".to_string(), world.exe.display().to_string());
    };
    let Some(apps) = app.parent().map(Path::to_path_buf) else {
        return Said::Failed("locate".to_string(), app.display().to_string());
    };
    let stage = apps.join(STAGE);
    // 上一次没删掉的：这一次开头删。
    if stage.exists() {
        remove(&stage);
    }
    let (verified, name) = match chosen(args, world, dmg_name) {
        Ok(chosen) => chosen,
        Err(said) => return said,
    };
    match fs::create_dir(&stage) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            return Said::NotWritable(apps);
        }
        Err(error) => return Said::Failed("stage".to_string(), error.to_string()),
    }
    let said = staged(world, &verified, &name, (&app, &stage));
    remove(&stage);
    said
}

/// 有了暂存目录以后：下载、挂上、核对、拷、卸下、换。暂存由调用的一方删。
fn staged(
    world: &mut World<'_>,
    verified: &Verified,
    name: &str,
    (app, stage): (&Path, &Path),
) -> Said {
    let version = verified.release.version.to_string();
    let dmg = match downloaded(world, verified, name) {
        Ok(dmg) => dmg,
        Err(said) => return said,
    };
    (world.step)(Step::Checking);
    let mount = world.temp.join(format!("miyu-upgrade-{version}-mount"));
    if let Err(error) = fs::create_dir_all(&mount) {
        return Said::Failed("mount".to_string(), error.to_string());
    }
    let attach = [
        "/usr/bin/hdiutil",
        "attach",
        "-nobrowse",
        "-readonly",
        "-mountpoint",
    ]
    .iter()
    .map(|word| (*word).to_string())
    .chain([mount.display().to_string(), dmg.display().to_string()])
    .collect::<Vec<_>>();
    if let Err(why) = succeeded(world, &attach) {
        return Said::Failed("attach".to_string(), why);
    }
    let copied = copied(world, &mount.join(APP), stage, &version);
    let detach = vec![
        "/usr/bin/hdiutil".to_string(),
        "detach".to_string(),
        mount.display().to_string(),
    ];
    if succeeded(world, &detach).is_err() {
        // 没卸下的留着挂着，不碍事：下一次开机就没了。
    }
    let new = match copied {
        Ok(new) => new,
        Err(said) => return said,
    };
    (world.step)(Step::Replacing);
    match swapped(world, app, &new, &stage.join("old.app")) {
        Ok(()) => Said::AppReplaced {
            from: world.current.to_string(),
            to: version,
            app: app.to_path_buf(),
        },
        Err((step, why)) => Said::Failed(step, why),
    }
}

/// 核对挂上的 `new_app`（`Info.plist` 的版本、里面的 `miyu --version`），用 `ditto` 拷进暂存，交回拷好的。
fn copied(world: &World<'_>, new_app: &Path, stage: &Path, version: &str) -> Result<PathBuf, Said> {
    let plist = new_app.join("Contents/Info.plist");
    let shown = world
        .host
        .query(
            "/usr/bin/plutil",
            &[
                "-extract",
                "CFBundleShortVersionString",
                "raw",
                "-o",
                "-",
                &plist.display().to_string(),
            ],
        )
        .map_err(|why| Said::Failed("plist".to_string(), why))?;
    let shown = shown.trim();
    let base = version.split('-').next().unwrap_or(version);
    if shown != version && shown != base {
        return Err(Said::WrongVersion {
            expected: version.to_string(),
            said: shown.to_string(),
        });
    }
    let expected = format!("miyu {version}");
    match (world.version_of)(&new_app.join("Contents/MacOS/miyu")) {
        Ok(said) if said.trim() == expected => {}
        Ok(said) => {
            return Err(Said::WrongVersion {
                expected,
                said: said.trim().to_string(),
            });
        }
        Err(why) => return Err(Said::Failed("run".to_string(), why)),
    }
    let into = stage.join(APP);
    let ditto = vec![
        "/usr/bin/ditto".to_string(),
        new_app.display().to_string(),
        into.display().to_string(),
    ];
    succeeded(world, &ditto).map_err(|why| Said::Failed("copy".to_string(), why))?;
    Ok(into)
}

/// 两次改名换掉 `app`：旧的挪成 `old`，新的 `new` 挪过去；第二次没成的把旧的挪回来。交回哪一步没成、系统的原话。
fn swapped(
    world: &mut World<'_>,
    app: &Path,
    new: &Path,
    old: &Path,
) -> Result<(), (String, String)> {
    (world.rename)(app, old).map_err(|error| ("move-old".to_string(), error.to_string()))?;
    if let Err(error) = (world.rename)(new, app) {
        if (world.rename)(old, app).is_err() {
            // 挪不回去的：旧的还在暂存里，报的话里说清是哪一步。
            return Err(("move-back".to_string(), error.to_string()));
        }
        return Err(("move-new".to_string(), error.to_string()));
    }
    Ok(())
}

/// 跑一条命令、等它跑完：退出码是 0 的算成，别的交回原因。
fn succeeded(world: &World<'_>, argv: &[String]) -> Result<(), String> {
    match world.host.install(argv)? {
        Some(0) => Ok(()),
        Some(code) => Err(format!("{}: exit status {code}", argv[0])),
        None => Err(format!("{}: killed by a signal", argv[0])),
    }
}
