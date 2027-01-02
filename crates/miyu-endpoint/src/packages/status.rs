//! 软件包的状态、开关、后台页（施工 F-6 上，`internal/blueprint/package-pages.md`，设计 `30-插件框架.md` 第十三节）：`package.list`
//! 每一项多的 `status`、`enabled`、`page` 照这里算；程序不在的扩展、小程序当没装（配置项、功能都不算），也照这里认。

use std::path::{Path, PathBuf};

use miyu_config::package::{Manifest, Mascot, PackageKind, Page, Theme};
use miyu_store::packages::{Found, locate};

use crate::Core;
use crate::extensions::State;

/// 有开关、起得来停得下的（施工 X-13 上）：扩展，带了 MCP 服务的 `bundle`。只带技能、脚本的 `bundle` 没有要起的东西，
/// 技能、脚本照预设开关（`skills.md`）。
pub(crate) fn runs(manifest: &Manifest) -> bool {
    match manifest.kind {
        PackageKind::Process => true,
        PackageKind::Bundle => !manifest.mcp.is_empty(),
        PackageKind::Builtin
        | PackageKind::Ui
        | PackageKind::Worker
        | PackageKind::Mascot
        | PackageKind::Theme => false,
    }
}

/// 包的程序叫什么：扩展、界面照 `[command]`，小程序照 `[worker]`；内置包、吉祥物包、`bundle` 没有程序（`bundle` 带的 MCP
/// 服务照它自己的命令起，施工 X-3）。
fn program(manifest: &Manifest) -> Option<&str> {
    match manifest.kind {
        PackageKind::Process | PackageKind::Ui => {
            manifest.command().map(|command| command.program.as_str())
        }
        PackageKind::Worker => manifest
            .worker
            .as_ref()
            .map(|worker| worker.program.as_str()),
        PackageKind::Builtin | PackageKind::Mascot | PackageKind::Theme | PackageKind::Bundle => {
            None
        }
    }
}

/// 主程序在哪：包的程序找它旁边的（`packages.md`「转交」）。测试里是测试程序自己。
fn main_program() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("miyu"))
}

/// 要程序的包，程序不在包目录 `dir` 的 `bin/` 里、也不在 `miyu` 旁边（`miyu_store::packages::locate`，施工 F-8 上再补）。
pub(crate) fn program_missing(dir: &Path, manifest: &Manifest) -> bool {
    program(manifest).is_some_and(|program| locate(program, dir, &main_program()).is_none())
}

/// 当没装（`package-pages.md`「程序不在就当没装」）：读成了的、核心拉起的那两种（扩展、小程序），程序不在。界面不算：它不是
/// 核心拉起的，连得上核心的界面自己就是程序在的证明（终端的会话 2026-10-10 提：开发时界面的程序不在 `miyu` 旁边）。
pub fn absent(found: &Found) -> bool {
    found.read.as_ref().is_ok_and(|manifest| {
        matches!(manifest.kind, PackageKind::Process | PackageKind::Worker)
            && program_missing(&found.files_dir(), manifest)
    })
}

/// 有没有后台页：清单写了 `[page]`，包目录里那个子目录下有 `index.html`。
pub(crate) fn page(found: &Found, manifest: &Manifest) -> bool {
    match &manifest.page {
        Some(Page::Dir(dir)) => found.files_dir().join(dir).join("index.html").is_file(),
        // 程序自己起服务的（施工 BP-1）：页面在不在问程序，清单写了就算有。
        Some(Page::Server) => true,
        None => false,
    }
}

/// 吉祥物包的模型文件、主题包的主题文件最大几个字节（施工 F-7、F-16）。
const DATA_MAX: u64 = 256 * 1024;

/// 吉祥物包的模型文件（施工 F-7，`packages.md`「吉祥物包」）：不在（照真实路径找，顺着链接出了包目录的也算不在）、超过
/// 256 KiB、不是 JSON 的对象，交回 `miyu check` 报的代码；好的没有。模型里面写得对不对由终端查。
pub(crate) fn mascot_problem(found: &Found, mascot: &Mascot) -> Option<&'static str> {
    data_problem(found, &mascot.model).map(|problem| match problem {
        Data::Missing => "mascot_missing",
        Data::TooBig => "mascot_too_big",
        Data::NotJson => "mascot_not_json",
    })
}

/// 外观包（施工 F-16、TH-1，`packages.md`「外观包」）的毛病和出在哪个路径上：终端主题文件同吉祥物的模型文件，代码换成
/// `theme_…`；网页主题目录不在（照真实路径找，顺着链接出了包目录的、不是目录的都算不在）报 `theme_missing`。网页目录里面
/// 怎么写由网页查。好的没有。
fn theme_problem<'a>(found: &Found, theme: &'a Theme) -> Option<(&'static str, &'a str)> {
    if let Some(file) = &theme.tui
        && let Some(problem) = data_problem(found, file)
    {
        let code = match problem {
            Data::Missing => "theme_missing",
            Data::TooBig => "theme_too_big",
            Data::NotJson => "theme_not_json",
        };
        return Some((code, file));
    }
    let dir = theme.web.as_deref()?;
    dir_missing(found, dir).then_some(("theme_missing", dir))
}

/// `miyu check` 报的外观包（[`theme_problem`]）和包带的网页部分（施工 WB-2，`packages.md`「网页部分」）的毛病，照这个先后：
/// `[web] dir` 不在（同网页主题目录，顺着链接出了包目录的、不是目录的都算不在）报 `web_missing`，带上那个目录。网页部分里面
/// 怎么写由网页查。都好的是空的。
pub(crate) fn dir_problems<'a>(
    found: &Found,
    manifest: &'a Manifest,
) -> impl Iterator<Item = (&'static str, &'a str)> {
    let theme = manifest
        .theme
        .as_ref()
        .and_then(|theme| theme_problem(found, theme));
    let web = manifest
        .web
        .as_deref()
        .filter(|dir| dir_missing(found, dir))
        .map(|dir| ("web_missing", dir));
    theme.into_iter().chain(web)
}

/// 包 `found` 里的目录 `dir` 不在：照真实路径找，出了包目录的、不是目录的都算不在。
fn dir_missing(found: &Found, dir: &str) -> bool {
    let root = std::fs::canonicalize(found.files_dir()).ok();
    !std::fs::canonicalize(found.files_dir().join(dir))
        .is_ok_and(|real| root.as_ref().is_some_and(|root| real.starts_with(root)) && real.is_dir())
}

/// 包里一份数据文件的毛病。
enum Data {
    Missing,
    TooBig,
    NotJson,
}

/// 包 `found` 里 `path` 那一份：在包目录里（照真实路径）、不超过 [`DATA_MAX`]、是 JSON 的对象。
fn data_problem(found: &Found, path: &str) -> Option<Data> {
    let root = std::fs::canonicalize(found.files_dir()).ok();
    let real = std::fs::canonicalize(found.files_dir().join(path)).ok();
    let Some(real) = real
        .filter(|real| root.as_ref().is_some_and(|root| real.starts_with(root)) && real.is_file())
    else {
        return Some(Data::Missing);
    };
    if std::fs::metadata(&real).map_or(true, |meta| meta.len() > DATA_MAX) {
        return Some(Data::TooBig);
    }
    let object = std::fs::read(&real)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|value| value.is_object());
    (!object).then_some(Data::NotJson)
}

/// `status`：`program_missing`、`off`、`dormant`、`running`、`starting`、`stopped`、`ready` 之一。`removed` 是出厂的包卸掉了。`bundle`
/// 开着的照它带的服务合起来算（[`crate::mcp::Servers::state`]）。
pub(crate) fn status(
    core: &Core,
    found: &Found,
    manifest: &Manifest,
    removed: bool,
) -> &'static str {
    let id = found.id.as_str();
    if program_missing(&found.files_dir(), manifest) {
        return "program_missing";
    }
    if removed {
        return "off";
    }
    if !runs(manifest) {
        // 没有程序、服务的包也有开关（施工 UX-1 补）：关着的写 `off`。出厂的内置包的开关是卸没卸，上面算过了。
        let shipped = found.layer == miyu_store::packages::Layer::Shipped;
        let (switches, _) = crate::extensions::read_switches(core);
        return match shipped && manifest.kind == PackageKind::Builtin
            || crate::extensions::package_on(&switches, id, manifest)
        {
            true => "ready",
            false => "off",
        };
    }
    if !crate::extensions::switched_on(core, id, manifest) {
        return "off";
    }
    match manifest.kind {
        // `bundle` 照它带的服务合起来算（施工 X-3 上）。
        PackageKind::Bundle => of_state(core.mcp.state(core, id, manifest).unwrap_or(State::Off)),
        _ => of_state(core.extensions.status(id).state),
    }
}

/// 开着的扩展这时在哪一步，写成列表上的状态：退避中的等着再拉起，算启动中。
fn of_state(state: State) -> &'static str {
    match state {
        State::Off => "off",
        State::Dormant => "dormant",
        State::Starting { .. } | State::Waiting { .. } => "starting",
        State::Running { .. } => "running",
        State::Stopped(_) => "stopped",
    }
}

/// `enabled`：每个包都有（施工 UX-1 补，项目主人 2026-11-17 定「人人有开关」）。出厂的内置包照有没有卸掉；别的照开关
/// （[`crate::extensions::package_on`]：扩展、带了服务的 `bundle` 没写的照清单，别的没写的开着）。`shipped` 是出厂的那一层。
pub(crate) fn enabled(
    core: &Core,
    id: &str,
    manifest: &Manifest,
    shipped: bool,
    removed: bool,
) -> Option<bool> {
    if manifest.kind == PackageKind::Builtin && shipped {
        return Some(!removed);
    }
    let (switches, _) = crate::extensions::read_switches(core);
    Some(!removed && crate::extensions::package_on(&switches, id, manifest))
}

#[cfg(test)]
mod tests;
