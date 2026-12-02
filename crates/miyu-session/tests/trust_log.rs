//! 关起来的会话里这一轮按什么判的那一行运行日志（施工 SEC-9，`internal/blueprint/session/actor.md`「运行日志」的 `turn trust`）：
//! 群里主人开口的一轮记 `trusted=true why=owner`，群友开口的记 `trusted=false why=member`，一轮一行；不写说话的人的平台身份。
//! 本机的会话不记。桥关掉了沙盒的群会话（施工 SEC-10）群友开口的也照级别跑，记 `trusted=true why=unsandboxed`。
//!
//! 只有这一个测试，自己一个进程：`tracing` 的调用点第一次被碰到时记下谁在听，别的测试同时碰到，这里装的订阅者可能漏听。

mod support;

use miyu_kernel::event::{Level, Permission};
use miyu_kernel::id::{ExternalId, VenueId};
use miyu_kernel::origin::{By, External};
use miyu_log::{LevelFilter, Memory};
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;
use support::{Home, Lines, Opening, alice, id, say, until_turn_ends, watch, within};

/// 群里的 `n` 号人，`owner` 是对应表认出的主人。
fn someone(n: u32, owner: bool) -> By {
    By::External(External {
        venue: VenueId::parse("qq:group:1").expect("合写法"),
        id: ExternalId::parse(&format!("qq:{n}")).expect("合写法"),
        owner,
        role: None,
        trusted: false,
    })
}

/// 场所 `venue` 的会话，关不关是 `confined`，关掉沙盒的是 `unsandboxed`，完全放开。
async fn session(
    home: &Home,
    script: &Script,
    venue: &str,
    (confined, unsandboxed): (bool, bool),
) -> Handle {
    let opening = Opening {
        permission: Permission {
            level: Level::Full,
            read_only: false,
        },
        attended: false,
        cwd: home.scratch.0.to_string_lossy().into_owned(),
        dirs: Vec::new(),
        sandbox: None,
    };
    let lines = Lines {
        venue: VenueId::parse(venue).expect("合写法"),
        confined,
        unsandboxed,
        ..Lines::default()
    };
    home.create_full(script, &Catalog::default(), opening, lines)
        .await
}

/// `by` 说一句，等这一轮说完。
async fn spoken(handle: &Handle, n: &str, by: By) {
    let mut pushes = watch(handle).await;
    within("回应", handle.command(id(n), by, say("在吗")))
        .await
        .expect("会话在跑");
    until_turn_ends(&mut pushes).await;
}

#[tokio::test]
async fn a_confined_turn_logs_who_it_goes_by() {
    let memory = Memory::new();
    let _listening = tracing::subscriber::set_default(miyu_log::subscriber(
        memory.clone(),
        LevelFilter::INFO,
        None,
    ));
    let home = Home::new();
    let script = Script::new([Play::Says("在。"), Play::Says("嗯。")]);
    let group = session(&home, &script, "qq:group:1", (true, false)).await;
    spoken(&group, "g1", someone(10001, true)).await;
    spoken(&group, "g2", someone(20002, false)).await;
    let local_script = Script::new([Play::Says("在。")]);
    let local = session(&home, &local_script, "local", (false, false)).await;
    spoken(&local, "l1", alice()).await;
    let open_script = Script::new([Play::Says("在。")]);
    let open = session(&home, &open_script, "qq:group:2", (true, true)).await;
    spoken(&open, "o1", someone(20002, false)).await;

    let lines = |session: &Handle| -> Vec<String> {
        memory
            .lines()
            .into_iter()
            .filter(|line| line.contains(session.id().as_str()) && line.contains(" turn trust "))
            .collect()
    };
    let group_lines = lines(&group);
    assert_eq!(group_lines.len(), 2, "{group_lines:#?}");
    assert!(
        group_lines[0].contains(" INFO ")
            && group_lines[0].ends_with(" trusted=true why=owner")
            && group_lines[1].ends_with(" trusted=false why=member"),
        "{group_lines:#?}"
    );
    assert!(
        group_lines.iter().all(|line| !line.contains("qq:")),
        "不写平台身份：{group_lines:#?}"
    );
    assert!(lines(&local).is_empty(), "本机的会话不记");
    let open_lines = lines(&open);
    assert_eq!(open_lines.len(), 1, "{open_lines:#?}");
    assert!(
        open_lines[0].ends_with(" trusted=true why=unsandboxed"),
        "{open_lines:#?}"
    );
}
