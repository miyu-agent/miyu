//! 原来认成毁灭性、直接拒的命令照普通命令走（施工 HZ-3，2026-12-07 项目主人定，`internal/blueprint/session/guard.md`）：真的
//! `shell`，完全放开下照跑、不问，没人能确认的也照跑；只读、沙盒用不了的照「执行命令问人」问，和别的命令一样。
//!
//! 这里的命令是真的 `shell` 跑的，两道都上，碰不到真东西：一是删的命令以 `..` 收尾，`rm` 不删 `..` 结尾的（GNU、BSD 的
//! `rm` 都拒）；PowerShell 里 `rm -rf` 的 `-rf` 不是参数，整条报错不跑。二是每次先把这次 shell 的 `HOME` 指到场地的假家目录
//! （[`at_home`]），`~` 落在场地里。

use std::path::{Path, PathBuf};

use miyu_kernel::event::{
    ApprovalRequested, Body, Event, Level, Permission, ToolResult, ToolStatus,
};
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::*;

/// 原来照删家目录拒的那一条（施工 5-17 到 HZ-2 的 `wiping_out_home_is_refused_even_with_full_access`）。
const WIPE_HOME: &str = "rm -rf ~/..";

/// 真的基础系统，`shell` 在里面。
fn tools() -> Catalog {
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    Catalog::new(miyu_basesystem::tools(&resources).expect("出厂的资源读得出来")).expect("合写法")
}

/// 会话的几样：只读、有没有人能确认、这台机器上的沙盒能不能用。
#[derive(Clone, Copy)]
struct Setting {
    read_only: bool,
    attended: bool,
    sandboxed: bool,
}

/// 完全放开、有人能确认、沙盒能用（假的助手，完全放开不进沙盒，走不到它）。
const FULL: Setting = Setting {
    read_only: false,
    attended: true,
    sandboxed: true,
};

/// 这次 shell 的 `HOME` 先指到 `home`（场地的假家目录），再跑 `command`。
fn at_home(home: &Path, command: &str) -> String {
    let home = home.to_string_lossy();
    match cfg!(windows) {
        true => format!("$env:HOME = '{home}'; {command}"),
        false => format!("export HOME='{home}'; {command}"),
    }
}

/// 在 `setting` 的会话里让她跑一次 `command`，等到问人或者有结果。
async fn ran(home: &Home, setting: Setting, command: &str) -> Handle {
    let command = at_home(&home.home, command);
    let args = serde_json::json!({ "command": command, "description": "Test" }).to_string();
    let script = Script::new([Play::calls(&[("shell", args.as_str())]), Play::Says("好。")]);
    let opening = Opening {
        permission: Permission {
            level: Level::Full,
            read_only: setting.read_only,
        },
        attended: setting.attended,
        cwd: home.home.to_string_lossy().into_owned(),
        dirs: Vec::new(),
        sandbox: setting.sandboxed.then(|| PathBuf::from("miyu-sandbox")),
    };
    let handle = home.create_as(&script, &tools(), opening).await;
    ask(&handle, "cmd-1", say("hi")).await.expect("会话在跑");
    until_logged(home, handle.id(), |log| {
        let kinds = kinds(log);
        kinds.contains(&"tool.approval_requested") || kinds.contains(&"tool.result")
    })
    .await;
    handle
}

fn requests(log: &[Event]) -> Vec<ApprovalRequested> {
    log.iter()
        .filter_map(|event| match &event.body {
            Body::ApprovalRequested(request) => Some((**request).clone()),
            _ => None,
        })
        .collect()
}

fn results(log: &[Event]) -> Vec<ToolResult> {
    log.iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => Some((**result).clone()),
            _ => None,
        })
        .collect()
}

/// 在 `setting` 的会话里跑 `command`：不问人、不拒，交给 `shell` 跑了；场地里的东西都还在。
async fn ran_without_asking(setting: Setting, command: &str) {
    let home = Home::outside_temp();
    let kept = home.home.join("kept.txt");
    std::fs::write(&kept, "x").expect("写得了");
    let handle = ran(&home, setting, command).await;
    let log = home.log(handle.id());
    assert!(requests(&log).is_empty(), "{command}：不问，{log:#?}");
    let result = results(&log).remove(0);
    assert_ne!(result.status, ToolStatus::Denied, "{command}：{result:?}");
    let text = format!("{:?}", result.blocks);
    assert!(!text.contains("never allowed"), "{command}：{text}");
    assert!(kept.is_file(), "{command}：场地里的东西都还在");
}

/// 原来照删家目录直接拒的（施工 SEC-8 起哪一级都拒），完全放开下照普通命令跑、不问。改之前这条是红的：结果是拒绝。
#[tokio::test]
async fn wiping_out_home_is_no_longer_refused_with_full_access() {
    ran_without_asking(FULL, WIPE_HOME).await;
}

/// 没人能确认的完全放开也一样跑（原来同样拒）。
#[tokio::test]
async fn unattended_full_access_runs_it_too() {
    let unattended = Setting {
        attended: false,
        ..FULL
    };
    ran_without_asking(unattended, WIPE_HOME).await;
}

/// 只读、沙盒用不了的：照别的命令一样问人（原来直接拒）。问着的时候什么都不跑。
#[tokio::test]
async fn read_only_without_a_sandbox_asks_like_any_command() {
    let home = Home::outside_temp();
    let setting = Setting {
        read_only: true,
        sandboxed: false,
        ..FULL
    };
    let handle = ran(&home, setting, WIPE_HOME).await;
    let log = home.log(handle.id());
    assert_eq!(requests(&log).len(), 1, "问人：{log:#?}");
    assert!(results(&log).is_empty(), "还没跑：{log:#?}");
}

/// 施工 FX-25：`target/tmp` 底下跑 git 找不到真的仓库，测试里的 git 命令碰不到真的仓库。
#[test]
fn git_under_the_test_scratch_finds_no_repository() {
    let home = Home::outside_temp();
    let scratch = home.scratch.0.join("work");
    let found = std::process::Command::new("git")
        .args(["rev-parse", "--git-dir"])
        .current_dir(&scratch)
        .output()
        .expect("有 git");
    assert_eq!(
        found.status.code(),
        Some(128),
        "找到了仓库：{}",
        String::from_utf8_lossy(&found.stdout)
    );
}
