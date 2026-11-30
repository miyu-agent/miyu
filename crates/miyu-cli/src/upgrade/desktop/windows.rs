//! Windows 的 MSI（施工 UP-7）：照界面语言挑一份 MSI，下载到 `%TEMP%\miyu-upgrade-<版本>\`、核对，起
//! `%SystemRoot%\System32\msiexec.exe /i <msi> /passive /promptrestart AUTOLAUNCHAPP=True`，自己马上退出。
//!
//! 为什么马上退出：MSI 里有一步自定义操作，装之前停掉安装目录里的托盘、`miyu core stop`、网页、`miyu` 这些进程（托盘
//! `packaging/windows/miyu.wxs`），`miyu upgrade` 自己也在里面。Tauri 的 updater 插件也是这样：起 `msiexec` 带 `/passive /promptrestart`，
//! 要重开时加 `AUTOLAUNCHAPP=True`，然后退出；我们的 MSI 照 Tauri 的 WiX 模板改的（托盘 AP-28：只装给当前用户，`MajorUpgrade`，带
//! `AUTOLAUNCHAPP` 的装完打开托盘），装、升都不要 UAC。起 `msiexec` 用 `std::process::Command`，不用 `ShellExecuteW`（工作区禁止
//! `unsafe`）。

use std::path::Path;

use super::super::flow::World;
use super::super::{Said, Upgrade};
use super::{PACKAGE, chosen, downloaded};
use crate::language::Language;

/// 照界面语言挑的那一份 MSI 的语言（MSI 装进去的文件三份一样）。
pub(crate) fn msi_language(language: Language) -> &'static str {
    match language {
        Language::Chinese => "zh-CN",
        Language::English => "en-US",
    }
}

/// 这一版、这种语言的 MSI 的文件名。
pub(crate) fn msi_name(version: &str, language: Language) -> String {
    format!(
        "{PACKAGE}-{version}-windows-x86_64-{}.msi",
        msi_language(language)
    )
}

/// 起 `msiexec` 的命令：`system_root` 是 `%SystemRoot%`（没有的照 `C:\Windows`）。
pub(crate) fn msiexec(system_root: Option<&str>, msi: &Path) -> Vec<String> {
    let root = system_root
        .filter(|root| !root.is_empty())
        .unwrap_or(r"C:\Windows");
    vec![
        format!(r"{}\System32\msiexec.exe", root.trim_end_matches('\\')),
        "/i".to_string(),
        msi.display().to_string(),
        "/passive".to_string(),
        "/promptrestart".to_string(),
        "AUTOLAUNCHAPP=True".to_string(),
    ]
}

/// 走一趟：找到、问、下、核对，交给 `msiexec`。
pub(crate) fn run(args: &Upgrade, world: &mut World<'_>) -> Said {
    let language = world.language;
    let (verified, name) = match chosen(args, world, |version| msi_name(version, language)) {
        Ok(chosen) => chosen,
        Err(said) => return said,
    };
    let msi = match downloaded(world, &verified, &name) {
        Ok(msi) => msi,
        Err(said) => return said,
    };
    let root = std::env::var("SystemRoot").ok();
    match world.host.launch(&msiexec(root.as_deref(), &msi)) {
        Ok(()) => Said::MsiStarted(verified.release.version.to_string()),
        Err(why) => Said::Failed("msiexec".to_string(), why),
    }
}
