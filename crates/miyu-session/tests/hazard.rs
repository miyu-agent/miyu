//! 毁灭性的命令（施工 5-17、SEC-8，`internal/blueprint/session/guard.md`）：真的 `shell`，认出来的直接拒（她拿到那一句，人看
//! 不到确认），完全放开、只读都拒，有没有人能确认都一样。施工 SEC-8（2026-12-01 项目主人定）以前问人的那几种里，git 的五种
//! 改成拒，别的不再拦、照普通命令跑。
//!
//! 这里的命令是真的 `shell` 跑的，规则坏了就会真跑（施工 SEC-8 补）：两道都上，碰不到真东西。一是删的命令都以 `..` 收尾，`rm`
//! 不删 `..` 结尾的；PowerShell 里 `rm -rf` 的 `-rf` 不是参数，整条报错不跑。二是每次先把这次 shell 的 `HOME` 指到场地的假
//! 家目录（[`at_home`]），`~` 落在场地里；git 跑在场地里，场地根上的 `.git` 文件让它找不到真的仓库（施工 FX-25）。

use std::path::{Path, PathBuf};

use miyu_kernel::event::{
    ApprovalRequested, Body, Event, Level, Permission, ToolResult, ToolStatus,
};
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::*;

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

/// 完全放开、有人能确认、沙盒能用（假的助手，拒了、问了都走不到它）。
const FULL: Setting = Setting {
    read_only: false,
    attended: true,
    sandboxed: true,
};

/// 这次 shell 的 `HOME` 先指到 `home`（场地的假家目录，和规则照的这次调用带的家目录是同一个），再跑 `command`。
fn at_home(home: &Path, command: &str) -> String {
    let home = home.to_string_lossy();
    match cfg!(windows) {
        true => format!("$env:HOME = '{home}'; {command}"),
        false => format!("export HOME='{home}'; {command}"),
    }
}

/// 在 `setting` 的会话里让她跑一次 `command`，这次 shell 的 `HOME` 照 [`at_home`] 指到场地的假家目录。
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

/// 在 `setting` 的会话里跑 `command`：不问人，拒了，她拿到的那一句说的是 `reason`。
async fn refused(setting: Setting, command: &str, reason: &str) {
    let home = Home::outside_temp();
    let handle = ran(&home, setting, command).await;
    let log = home.log(handle.id());
    assert!(requests(&log).is_empty(), "{command}：不问，{log:#?}");
    let result = results(&log).remove(0);
    assert_eq!(result.status, ToolStatus::Denied, "{command}");
    let text = format!("{:?}", result.blocks);
    let expected = format!("Not run: this command {reason}, which is never allowed.");
    assert!(text.contains(&expected), "{command}：{text}");
}

/// 删家目录：`~/..` 照删家目录（或者它上面的）拒；规则坏了真跑起来，`rm` 也不删 `..` 结尾的。
#[tokio::test]
async fn wiping_out_home_is_refused_even_with_full_access() {
    refused(FULL, "rm -rf ~/..", "would delete the home directory").await;
}

/// git 的五种（施工 SEC-8）：原来完全放开下问人，现在直接拒，不出确认。
#[tokio::test]
async fn destructive_git_is_refused_without_asking() {
    for (command, reason) in [
        (
            "git push --force",
            "would overwrite commit history on the remote",
        ),
        (
            "git reset --hard",
            "would reset the index and the working tree, discarding uncommitted changes",
        ),
        ("git clean -fdx", "would delete untracked files"),
        (
            "git checkout -- .",
            "would discard uncommitted changes to files in the working tree",
        ),
        ("git stash drop", "would permanently delete stashed changes"),
    ] {
        refused(FULL, command, reason).await;
    }
}

/// 拒在每一档都生效（施工 SEC-8）：只读、沙盒用不了的时候原来照「执行命令问人」，人点了允许 `rm -rf ~` 就在沙盒外跑了；没人能
/// 确认的一样拒，说的是同一句。命令以 `..` 收尾：万一规则坏了，完全放开、没人确认的那一档会真跑，`rm` 不删 `..` 结尾的。
#[tokio::test]
async fn read_only_and_unattended_sessions_refuse_it_too() {
    let reason = "would delete the home directory";
    for setting in [
        Setting {
            read_only: true,
            sandboxed: false,
            ..FULL
        },
        Setting {
            read_only: true,
            ..FULL
        },
        Setting {
            attended: false,
            ..FULL
        },
    ] {
        refused(setting, "rm -rf ~/no-such-dir/..", reason).await;
    }
    refused(
        Setting {
            read_only: true,
            sandboxed: false,
            ..FULL
        },
        "git push --force",
        "would overwrite commit history on the remote",
    )
    .await;
}

/// 解开 `$'…'`、接上 `~名字` 以后照字面判（施工 SEC-8）：真的 `shell`，`$'\x2f'tmp/..` 照删根目录拒，当前用户的
/// `~名字/x/..` 照删家目录拒（照这次调用带的家目录，测试里是场地的假家目录）。两条都以 `..` 收尾：万一规则坏了真跑起来，`rm`
/// 不删 `..` 结尾的，碰不到根目录和真的家目录（shell 照 `/etc/passwd` 展开 `~名字`，那是跑测试的人真的家目录）。PowerShell
/// 没有这两种写法，只在 Unix 上跑。
#[cfg(unix)]
#[tokio::test]
async fn escapes_and_user_homes_are_read_before_judging() {
    refused(
        FULL,
        "rm -rf $'\\x2f'tmp/..",
        "would delete the root directory",
    )
    .await;
    let user = std::env::var("USER").unwrap_or_default();
    if !user.is_empty() {
        let command = format!("rm -rf ~{user}/no-such-dir/..");
        refused(FULL, &command, "would delete the home directory").await;
    }
}

/// 不再拦的（施工 SEC-8）：原来照「删的目标说不清」问人的，完全放开下照普通命令跑。删的是工作目录下一个没有的目录，真跑了也
/// 碰不到什么。PowerShell 里 `rm -rf` 本来就报错，只在 Unix 上跑。
#[cfg(unix)]
#[tokio::test]
async fn what_is_no_longer_stopped_runs_without_asking() {
    let home = Home::outside_temp();
    let handle = ran(&home, FULL, "rm -rf \"$(printf no-such-dir)\"").await;
    let log = home.log(handle.id());
    assert!(requests(&log).is_empty(), "不问：{log:#?}");
    let result = results(&log).remove(0);
    assert_eq!(result.status, ToolStatus::Ok, "跑了：{result:?}");
}

#[tokio::test]
async fn ordinary_commands_are_not_held_up() {
    let home = Home::outside_temp();
    let handle = ran(&home, FULL, "git status").await;
    assert!(
        requests(&home.log(handle.id())).is_empty(),
        "完全放开照旧不问"
    );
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
