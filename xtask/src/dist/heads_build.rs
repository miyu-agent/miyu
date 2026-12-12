//! 取头、对版本、编终端和网页（施工 RL-8 从 `dist.rs` 挪出来；托盘的在 `applet.rs`）。
//!
//! - 照 `heads.toml` 把三个头取进 `<dist>/heads/<编号>/`（克隆过的拉一下），检出钉的那一份、清掉多余的文件，核对检出的提交
//!   （`fetch.rs`）；再照核心的版本对头的版本（`stamp.rs`，施工 RL-6）。
//! - 终端：`cargo build --release --locked`，认排函数的带上清单（施工 LW-6），macOS 带垫片（施工 MO-3）。
//! - 网页：编 `miyu-web`，再用网页仓库的 `tools/pack-web.py --stage` 搭包文件夹（带 `bin/`，终端版以外的几份要的样子不同，
//!   各自去掉）。

use std::path::{Path, PathBuf};

use super::fetch::{fetch, python, status, tracked};
use super::layout::remove;
use super::{WEB_PROGRAM, head_cargo, released, say, stamp};
use crate::heads::{self, Pin};
use crate::order;

/// 三个头的检出。
pub(super) struct Checkouts {
    pub(super) tui: PathBuf,
    pub(super) web: PathBuf,
    pub(super) applet: PathBuf,
}

/// 编好的网页。
pub(super) struct Web {
    /// `miyu-web` 程序。
    pub(super) binary: PathBuf,
    /// `pack-web.py --stage` 搭好的包文件夹，带 `bin/`。
    pub(super) stage: PathBuf,
}

/// 照 `pins`（`heads::pins` 的先后：终端、网页、托盘）把头取进 `<work>/heads/<编号>/`，照核心的版本 `version` 对版本。
///
/// # Errors
///
/// 不是正好三个头；取、检出、对版本哪一步不成。
pub(super) fn fetch_all(work: &Path, pins: &[Pin], version: &str) -> Result<Checkouts, String> {
    let mut dirs = Vec::new();
    for pin in pins {
        let dir = work.join("heads").join(&pin.id);
        say(&format!("取 {} {}", pin.id, pin.rev));
        fetch(&dir, pin)?;
        dirs.push(dir);
    }
    let ids: Vec<&str> = pins.iter().map(|pin| pin.id.as_str()).collect();
    let [tui, web, applet] = <[PathBuf; 3]>::try_from(dirs)
        .ok()
        .filter(|_| ids == ["tui", "webui", "applet"])
        .ok_or_else(|| {
            format!(
                "{} 里要正好 tui、webui、applet 三个头，读到的是 {ids:?}",
                heads::PATH
            )
        })?;
    // 核对头的版本自洽与最低核心版本要求（施工 IR-0）：不再强制与核心同号。
    for (pin, dir) in pins.iter().zip([&tui, &web, &applet]) {
        say(&format!("对 {} 的版本", pin.id));
        stamp::head(&pin.id, dir, version)?;
    }
    Ok(Checkouts { tui, web, applet })
}

/// 编终端：`list` 是排函数的清单（认的才有），`shims` 是 macOS 的垫片。交回垫片写出的符号清单（没带垫片的是 `None`）。
///
/// # Errors
///
/// 编不过。
pub(super) fn tui(
    checkout: &Path,
    target: &str,
    list: Option<&Path>,
    shims: Option<&order::macos::Shims>,
) -> Result<Option<PathBuf>, String> {
    say("编终端");
    let mut build = head_cargo(checkout);
    released(&mut build, target);
    if let Some(list) = list {
        build.env(order::VARIABLE, list);
    }
    build.args(["build", "--release", "--locked"]);
    match shims {
        Some(shims) => Ok(Some(shims.tui.build(&mut build, &say)?)),
        None => status(&mut build).map(|()| None),
    }
}

/// 终端的包文件夹：仓库里 `tui/` 下登记了的文件，加上它的 `LICENSE`、`THIRD-PARTY-LICENSES.txt`（同它的发版模板）；交回源文件
/// 和在包文件夹里的位置。
///
/// # Errors
///
/// `git ls-files` 不成。
pub(super) fn tui_package(checkout: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let mut files: Vec<(PathBuf, PathBuf)> = tracked(checkout, "tui")?
        .into_iter()
        .map(|file| {
            let inside = file.strip_prefix("tui").unwrap_or(&file).to_path_buf();
            (checkout.join(&file), inside)
        })
        .collect();
    for name in ["LICENSE", "THIRD-PARTY-LICENSES.txt"] {
        files.push((checkout.join(name), PathBuf::from(name)));
    }
    Ok(files)
}

/// 编网页、搭它的包文件夹（`<work>/heads/webui-stage/`）。
///
/// # Errors
///
/// 编不过、找不到 python、`pack-web.py` 不成。
pub(super) fn web(checkout: &Path, work: &Path, target: &str) -> Result<Web, String> {
    say("编网页");
    status(released(&mut head_cargo(checkout), target).args([
        "build",
        "--release",
        "--locked",
        "-p",
        WEB_PROGRAM,
    ]))?;
    let binary = checkout
        .join("target/release")
        .join(format!("{WEB_PROGRAM}{}", std::env::consts::EXE_SUFFIX));
    let stage = work.join("heads").join("webui-stage");
    remove(&stage)?;
    say("搭网页的包文件夹");
    status(
        python()?
            .current_dir(checkout)
            .arg("tools/pack-web.py")
            .arg("--stage")
            .arg(&stage)
            .arg("--binary")
            .arg(&binary)
            .arg("--target")
            .arg(target),
    )?;
    Ok(Web { binary, stage })
}
