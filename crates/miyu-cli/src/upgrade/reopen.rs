//! 托盘发起的升级做完以后重新打开托盘（`--reopen`，施工 UP-6、托盘 AP-26）：托盘先退出，再起 `miyu upgrade --yes --reopen`；
//! 不管升成没成，这里都再打开它，不然人点了「升级」以后托盘就没了。
//!
//! 找法：`miyu` 在 macOS 的 `.app` 里的照 `open <.app>` 打开（施工 UP-7：交给系统，同从访达打开）；别的找 `miyu` 真实位置旁边的
//! `miyu-applet`（桌面版的安装包里它们在一起），没有的照名字交给系统在 `PATH` 里找（Linux 的系统包装在 `/usr/bin`，`miyu` 的真实
//! 位置在 `/usr/lib/miyu`）。标准输入输出都接空，不等它。打不开的在标准错误上说一句。Windows 的 MSI 装完由安装程序自己打开托盘，
//! 不走这里（`upgrade.rs`）。

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// 托盘程序的名字。
const APPLET: &str = "miyu-applet";

/// 再打开托盘。
pub(crate) fn tray() {
    let exe = std::env::current_exe()
        .and_then(|exe| exe.canonicalize())
        .ok();
    let mut command = match exe.as_deref().and_then(super::marker::app_of) {
        Some(app) => {
            let mut open = Command::new("/usr/bin/open");
            open.arg(app);
            open
        }
        None => {
            let beside = exe
                .as_deref()
                .and_then(|exe| exe.parent().map(|dir| dir.join(program())))
                .filter(|path| path.is_file());
            Command::new(beside.unwrap_or_else(|| PathBuf::from(program())))
        }
    };
    let program = PathBuf::from(command.get_program());
    let opened = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Err(error) = opened {
        crate::diagnostic::note(
            &mut std::io::stderr(),
            &format!("{}: {error}", program.display()),
        );
    }
}

/// 这个系统上托盘程序的文件名。
fn program() -> String {
    format!("{APPLET}{}", std::env::consts::EXE_SUFFIX)
}
