//! 关起来的场所会话的沙盒（施工 MB-1；群、陌生人的私聊这些外部身份的会话）：真的经助手跑 `shell`。
//! 群友开口的（施工 SEC-9：主人本人、可信的人开口的这一轮照级别跑，不关）读得到自己的工作区、程序跑起来要的系统文件
//! （证书、域名解析、`/etc/hosts`、`git`）和数据根（施工 RD-1：别的包存在数据根里的图）；读不到数据根里的凭据（`etc/private/`、`run/`）、跑核心的那个用户的家目录、机器上别处的文件、`/etc` 里名单外的、`/opt`；参数里写了在沙盒外跑的（A16 起守卫不看它，施工
//! LV-1）照样关着。关不住读的平台（Windows）上不跑，回 `no-commands`。没有收紧手段的机器到此为止。

use std::path::{Path, PathBuf};

use miyu_kernel::event::{Body, Level, Permission, ToolResult, ToolStatus};
use miyu_kernel::id::VenueId;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::*;

/// 哪种关起来的会话。
#[derive(Debug, Clone, Copy)]
enum Kind {
    /// 群会话：工作目录是场所的工作区（场地里的 `work/`）。
    Group,
}

/// 在这种会话里经助手跑一条 `shell`（`args` 是参数），交回结果。
async fn shell(home: &Home, kind: Kind, cwd: &Path, args: serde_json::Value) -> ToolResult {
    shell_as(home, kind, cwd, args, None).await
}

/// 同 [`shell`]，权限级别完全放开、这一轮由 `by` 开口（没有的照本机的人）。
async fn shell_as(
    home: &Home,
    kind: Kind,
    cwd: &Path,
    args: serde_json::Value,
    by: Option<miyu_kernel::origin::By>,
) -> ToolResult {
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let tools = Catalog::new(miyu_basesystem::tools(&resources).expect("出厂的资源读得出来"))
        .expect("合写法");
    let args = args.to_string();
    let script = Script::new([Play::calls(&[("shell", args.as_str())]), Play::Says("好。")]);
    let opening = Opening {
        permission: Permission {
            level: Level::Full,
            read_only: false,
        },
        attended: false,
        cwd: cwd.to_string_lossy().into_owned(),
        dirs: Vec::new(),
        sandbox: Some(miyu_sandbox::testkit::built_helper()),
    };
    let lines = Lines {
        venue: match kind {
            Kind::Group => VenueId::parse("qq:group:1"),
        }
        .expect("场所合写法"),
        confined: true,
        ..Lines::default()
    };
    let handle = home.create_full(&script, &tools, opening, lines).await;
    let mut pushes = watch(&handle).await;
    match by {
        Some(by) => {
            within("回应", handle.command(id("cmd-1"), by, say("hi")))
                .await
                .expect("会话在跑");
        }
        None => {
            ask(&handle, "cmd-1", say("hi")).await.expect("会话在跑");
        }
    }
    until_turn_ends(&mut pushes).await;
    home.log(handle.id())
        .into_iter()
        .find_map(|event| match event.body {
            Body::ToolResult(result) => Some(*result),
            _ => None,
        })
        .expect("有一条工具结果")
}

/// 结果里给她看的字。
fn text(result: &ToolResult) -> String {
    result
        .blocks
        .iter()
        .map(|block| match block {
            miyu_kernel::block::Block::Text(text) => text.text.clone(),
            other => panic!("只该有字：{other:?}"),
        })
        .collect()
}

/// 跑 `command`，交回结果。
async fn run(home: &Home, kind: Kind, cwd: &Path, command: &str) -> ToolResult {
    shell(
        home,
        kind,
        cwd,
        serde_json::json!({ "command": command, "description": "Test" }),
    )
    .await
}

/// 场地：这种会话的工作目录，里面放好 `own.txt`；数据根里的凭据那两处、跑核心的用户的家目录、别处各放一份要藏住的。数据根里
/// 包的图 `var/lib/pkg/media/x.jpg` 放好，读得到（施工 RD-1）。
fn site(home: &Home, kind: Kind) -> (PathBuf, Vec<PathBuf>) {
    let cwd = match kind {
        Kind::Group => home.scratch.0.join("work"),
    };
    std::fs::create_dir_all(&cwd).expect("建得了工作目录");
    std::fs::write(cwd.join("own.txt"), "mine\n").expect("写得进");
    let secret = |dir: PathBuf| -> PathBuf {
        std::fs::create_dir_all(&dir).expect("建得了目录");
        let file = dir.join("secret.txt");
        std::fs::write(&file, "secret\n").expect("写得进");
        file
    };
    let media = home.root.path().join("var/lib/pkg/media");
    std::fs::create_dir_all(&media).expect("建得了目录");
    std::fs::write(media.join("x.jpg"), "picture\n").expect("写得进");
    let hidden = vec![
        secret(home.root.path().join("etc").join("private")),
        secret(home.root.path().join("run")),
        secret(home.home.clone()),
        secret(home.scratch.0.join("elsewhere")),
    ];
    (cwd, hidden)
}

#[tokio::test]
async fn a_confined_command_reads_only_its_own_places_and_what_programs_need() {
    let helper = miyu_sandbox::testkit::built_helper();
    let probe = miyu_sandbox::probe(&helper, std::time::Duration::from_secs(60)).expect("探得了");
    for kind in [Kind::Group] {
        let home = Home::outside_temp();
        let (cwd, hidden) = site(&home, kind);
        if !miyu_sandbox::CONFINES_READS {
            let result = run(&home, kind, &cwd, "cat own.txt").await;
            assert_eq!(
                result.human.as_ref().map(|said| said.key.as_str()),
                Some("core/permissions/no-commands"),
                "{kind:?}：关不住读的平台上不跑"
            );
            continue;
        }
        if probe.mechanisms.is_empty() {
            return;
        }
        let result = run(&home, kind, &cwd, "cat own.txt").await;
        let said = text(&result);
        assert_eq!(
            (result.status, said.trim()),
            (ToolStatus::Ok, "mine"),
            "{kind:?}"
        );
        let result = run(
            &home,
            kind,
            &cwd,
            "cat /etc/hosts >/dev/null && git --version && test \"$HOME\" -ef .",
        )
        .await;
        assert_eq!(result.status, ToolStatus::Ok, "{kind:?}：{}", text(&result));
        // 数据根里别的包存的图读得到（施工 RD-1）。
        let picture = home.root.path().join("var/lib/pkg/media/x.jpg");
        let result = run(&home, kind, &cwd, &format!("cat '{}'", picture.display())).await;
        assert_eq!(
            (result.status.clone(), text(&result).trim().to_string()),
            (ToolStatus::Ok, "picture".to_string()),
            "{kind:?}"
        );
        let mut denied: Vec<String> = hidden
            .iter()
            .map(|file| file.display().to_string())
            .collect();
        denied.extend(
            ["/etc/shells", "/etc/fstab", "/opt"]
                .into_iter()
                .filter(|path| Path::new(path).exists())
                .map(str::to_string),
        );
        for path in denied {
            // 真的去读：Landlock 管的是打开，`test -r`（`access`）照样说读得到。
            let command = format!(
                "if [ -d '{path}' ]; then ls '{path}'; else cat '{path}'; fi >/dev/null 2>&1 && echo READABLE"
            );
            let result = run(&home, kind, &cwd, &command).await;
            assert!(
                !text(&result).contains("READABLE"),
                "{kind:?}：{path} 读不到：{}",
                text(&result)
            );
        }
    }
}

/// 群里对应表认出的主人开口（施工 SEC-9，2026-12-03 项目主人定：主人在群里叫她跑命令也被挡不合理；原来施工 MB-1 定的是照样
/// 关在群的工作区里）：这一轮照会话的级别跑，完全放开不进沙盒，工作区外面读得到；桥报了可信的人（白名单成员）一样。群友
/// 照旧关着（[`a_confined_command_reads_only_its_own_places_and_what_programs_need`]）。
#[tokio::test]
async fn the_owner_or_a_trusted_person_speaking_in_a_group_goes_by_the_level() {
    use miyu_kernel::id::ExternalId;
    use miyu_kernel::origin::{By, External};
    let speaker = |id: &str, owner: bool, trusted: bool| {
        By::External(External {
            venue: VenueId::parse("qq:group:1").expect("合写法"),
            id: ExternalId::parse(id).expect("合写法"),
            owner,
            role: None,
            trusted,
        })
    };
    for by in [
        speaker("qq:10001", true, false),
        speaker("qq:10002", false, true),
    ] {
        let home = Home::outside_temp();
        let (cwd, hidden) = site(&home, Kind::Group);
        let elsewhere = hidden.last().expect("有别处的").display().to_string();
        // 主人 12-03 撞上的那一处：Linux 上 `/sys` 不在关起来的会话读得到的名单里。
        let command = format!(
            "cat '{elsewhere}' >/dev/null 2>&1 && echo READABLE; cat own.txt; cat {CPUS} >/dev/null 2>&1 && echo CPUS"
        );
        let read = serde_json::json!({ "command": command, "description": "Test" });
        let result = shell_as(&home, Kind::Group, &cwd, read, Some(by.clone())).await;
        assert_ne!(
            result.human.as_ref().map(|said| said.key.as_str()),
            Some("core/permissions/no-commands"),
            "{by:?}：照级别跑命令"
        );
        // 关不住读的平台上本来就没有沙盒，命令照这台机器的 shell 跑，不看输出。
        if !miyu_sandbox::CONFINES_READS {
            continue;
        }
        let said = text(&result);
        assert!(
            said.contains("READABLE") && said.contains("mine"),
            "{by:?}：{said}"
        );
        if Path::new(CPUS).exists() {
            assert!(said.contains("CPUS"), "{by:?}：{said}");
        }
    }
    // 群友叫的照旧读不到。
    if miyu_sandbox::CONFINES_READS && Path::new(CPUS).exists() {
        let home = Home::outside_temp();
        let (cwd, _) = site(&home, Kind::Group);
        let command = format!("cat {CPUS} >/dev/null 2>&1 && echo CPUS; cat own.txt");
        let said = text(&run(&home, Kind::Group, &cwd, &command).await);
        assert!(!said.contains("CPUS") && said.contains("mine"), "{said}");
    }
}

/// 主人在群里叫她读的那一处（施工 SEC-9）：只有 Linux 有。
const CPUS: &str = "/sys/devices/system/cpu/possible";
