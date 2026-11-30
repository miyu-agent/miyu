//! 托盘和桌面版（施工 RL-8，`internal/construction/RL-8-托盘进头表.md`）：托盘照 `heads.toml` 由核心统一编，不再自己发版。
//!
//! - 编 `miyu-applet`：在托盘的检出里 `cargo build --release --locked`，macOS 带最低系统 12.0（[`super::released`]）；Windows
//!   的 C 运行库由 `release.yml` 的环境变量静态链进去（施工 CRT-1）。
//! - Linux 的零件包 `miyu-applet-<版本>-linux-<架构>.tar.gz`（[`stage_part`]）：一层同名目录，里面照 `/usr` 摆，打 deb、rpm、
//!   pacman 包的任务原样放进 `/usr`：
//!   - `bin/miyu-applet`；
//!   - `share/applications/miyu-applet.desktop`：照托盘仓库的 `packaging/linux/miyu-applet.desktop` 填，名字不能改，系统通知
//!     认它；
//!   - `share/icons/hicolor/<尺寸>/apps/miyu-applet.png`：托盘仓库的 `icons/<尺寸>.png`；
//!   - `share/licenses/miyu-applet/LICENSE`、`THIRD-PARTY-LICENSES.txt`。
//! - 桌面版暂存目录 `<dist>/stage/desktop-<系统>/`（[`desktop`]），不打压缩包、不发布，给打 msi、dmg 的任务（托盘仓库的
//!   `packaging/stage.py --from`）和 Linux 的完整包用：
//!   - 程序放一起：核心的（`CORE`）、`miyu-web`、`miyu-applet`；macOS、Windows 的另带 `miyu-tui`（[`desktop_has_tui`]）；
//!   - `resources/`：核心登记了的资源，加上网页的包文件夹 `packages/webui/`（不带 `bin/`，程序在 `miyu` 旁边）；
//!   - `licenses/miyu/`（`LICENSE`、`LICENSES/`、核心的第三方清单）、`licenses/miyu-web/`、`licenses/miyu-applet/`（各自的
//!     `LICENSE`、第三方清单）；带终端的另有 `resources/packages/tui/`（同终端版）、`licenses/miyu-tui/`。

use std::path::{Path, PathBuf};

use super::layout::{copy, copy_tree, executable, make_dir, remove, write};
use super::{
    APPLET_PROGRAM, Built, TUI_PROGRAM, check, head_cargo, macos_chained, released, say, status,
};

/// 托盘零件包里图标的几种尺寸，照托盘仓库 `icons/<尺寸>.png`。
pub(super) const ICONS: [&str; 3] = ["32x32", "128x128", "256x256"];

/// 托盘仓库里桌面文件的模板。
const DESKTOP_TEMPLATE: &str = "packaging/linux/miyu-applet.desktop";

/// 编托盘，交回程序。
///
/// # Errors
///
/// 编不过、编完没有程序。
pub(super) fn build(checkout: &Path, target: &str) -> Result<PathBuf, String> {
    say("编托盘");
    status(released(&mut head_cargo(checkout), target).args(["build", "--release", "--locked"]))?;
    let program = checkout
        .join("target/release")
        .join(format!("{APPLET_PROGRAM}{}", std::env::consts::EXE_SUFFIX));
    match program.is_file() {
        true => Ok(program),
        false => Err(format!("编完没有 {}", program.display())),
    }
}

/// 这一种系统出不出托盘的零件包：只有 Linux 出（macOS、Windows 的托盘只在桌面版的安装包里）。
pub(super) fn part_wanted(target: &str) -> bool {
    target.starts_with("linux")
}

/// 托盘零件包的名字（不带后缀），也是里面那一层目录的名字。
pub(super) fn part_name(version: &str, target: &str) -> String {
    format!("{APPLET_PROGRAM}-{version}-{target}")
}

/// 托盘零件包里该有的文件（相对那一层目录，`/` 分开），照名字排。
pub(super) fn part_files() -> Vec<String> {
    let mut files = vec![
        format!("bin/{APPLET_PROGRAM}"),
        format!("share/applications/{APPLET_PROGRAM}.desktop"),
        format!("share/licenses/{APPLET_PROGRAM}/LICENSE"),
        format!("share/licenses/{APPLET_PROGRAM}/THIRD-PARTY-LICENSES.txt"),
    ];
    files.extend(
        ICONS
            .iter()
            .map(|size| format!("share/icons/hicolor/{size}/apps/{APPLET_PROGRAM}.png")),
    );
    files.sort();
    files
}

/// 照托盘仓库的模板填桌面文件：同它原来打 deb 时的填法（`{{exec}}`、`{{icon}}` 是程序名，`{{categories}}` 是 `Utility;`）。
///
/// # Errors
///
/// 填完还有 `{{…}}`：模板多了不认识的空。
pub(super) fn desktop_entry(template: &str) -> Result<String, String> {
    let text = template
        .replace("{{exec}}", APPLET_PROGRAM)
        .replace("{{icon}}", APPLET_PROGRAM)
        .replace("{{categories}}", "Utility;");
    match text.contains("{{") {
        true => Err(format!("{DESKTOP_TEMPLATE} 里还有没填的空：{text}")),
        false => Ok(text),
    }
}

/// 搭托盘的零件包目录 `dir`（不能已经有）：`checkout` 是托盘的检出，`program` 是编好的托盘。
///
/// # Errors
///
/// 目录已经有了、模板读不了或者填不完、拷不过去。
pub(super) fn stage_part(checkout: &Path, program: &Path, dir: &Path) -> Result<(), String> {
    if dir.exists() {
        return Err(format!("{} 已经有了", dir.display()));
    }
    let bin = dir.join("bin").join(APPLET_PROGRAM);
    copy(program, &bin)?;
    executable(&bin)?;
    let template = super::read(&checkout.join(DESKTOP_TEMPLATE))?;
    let applications = dir.join("share/applications");
    make_dir(&applications)?;
    write(
        &applications.join(format!("{APPLET_PROGRAM}.desktop")),
        &desktop_entry(&template)?,
    )?;
    for size in ICONS {
        copy(
            &checkout.join("icons").join(format!("{size}.png")),
            &dir.join(format!(
                "share/icons/hicolor/{size}/apps/{APPLET_PROGRAM}.png"
            )),
        )?;
    }
    for name in ["LICENSE", "THIRD-PARTY-LICENSES.txt"] {
        copy(
            &checkout.join(name),
            &dir.join(format!("share/licenses/{APPLET_PROGRAM}/{name}")),
        )?;
    }
    Ok(())
}

/// 这一种系统的桌面版带不带终端：macOS、Windows 的带（dmg、msi 是全家桶，主人 2026-11-30 晚定），Linux 的不带（Linux 的桌面版
/// 系统包照零件打，终端是单独的 `miyu-tui` 包）。
pub(super) fn desktop_has_tui(target: &str) -> bool {
    !target.starts_with("linux")
}

/// 桌面版暂存目录的位置：`<dist>/stage/desktop-<系统>/`。
pub(super) fn desktop_dir(work: &Path, target: &str) -> PathBuf {
    work.join("stage").join(format!("desktop-{target}"))
}

/// 搭桌面版暂存目录（见模块的说明），上一次的先删掉；macOS 上核对每个程序是链式修正。交回目录。
///
/// # Errors
///
/// 拷不过去、核心的资源里已经有网页的包文件夹、macOS 的程序不是照 12.0 编的。
pub(super) fn desktop(built: &Built) -> Result<PathBuf, String> {
    let dir = desktop_dir(&built.work, &built.target);
    say(&format!("搭 {}", dir.display()));
    remove(&dir)?;
    make_dir(&dir)?;
    let tui = desktop_has_tui(&built.target);
    let mut programs = built.core_programs.clone();
    if tui {
        programs.push(built.tui_program.clone());
    }
    programs.push(built.web.binary.clone());
    programs.push(built.applet_program.clone());
    for program in &programs {
        let name = program
            .file_name()
            .ok_or_else(|| format!("{} 不是文件", program.display()))?;
        let to = dir.join(name);
        copy(program, &to)?;
        executable(&to)?;
    }
    let resources = dir.join("resources");
    for file in &built.resource_files {
        copy(&built.resources.join(file), &resources.join(file))?;
    }
    let web = resources.join("packages").join("webui");
    if web.exists() {
        return Err("核心的 resources/packages/ 里已经有 webui，和网页的包文件夹撞了".to_string());
    }
    copy_tree(&built.web.stage, &web, &["bin"])?;
    if tui {
        for (from, inside) in &built.tui_package {
            copy(from, &resources.join("packages").join("tui").join(inside))?;
        }
    }
    let licenses = dir.join("licenses");
    let core = licenses.join("miyu");
    copy(&built.root.join("LICENSE"), &core.join("LICENSE"))?;
    write(&core.join("THIRD-PARTY-LICENSES.txt"), &built.core_notices)?;
    for file in &built.core_licenses {
        copy(&built.root.join(file), &core.join(file))?;
    }
    let mut parts = vec![
        ("miyu-web", &built.web.stage),
        (APPLET_PROGRAM, &built.heads.applet),
    ];
    if tui {
        parts.push((TUI_PROGRAM, &built.heads.tui));
    }
    for (part, from) in parts {
        for name in ["LICENSE", "THIRD-PARTY-LICENSES.txt"] {
            copy(&from.join(name), &licenses.join(part).join(name))?;
        }
    }
    macos_chained(&built.target, &dir, &check::desktop_programs(&built.target))?;
    Ok(dir)
}

#[cfg(test)]
mod tests;
