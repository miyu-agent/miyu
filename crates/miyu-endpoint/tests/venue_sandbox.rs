//! 场所会话的沙盒开关（施工 SEC-10，`internal/blueprint/venues.md`「`venue.session`」）：桥在 `venue.session`（找回已有的会话
//! 时也看）、`session.configure` 里写 `sandbox: false`，记一条带它的 `session.policy_changed`（`by` 是桥），之后群友叫的一轮也
//! 照会话的级别跑：要执行命令的工具不再照「这里不能跑命令」拒，交到扩展手里；再报一样的什么都不记。别的连接写这一格照没批
//! `act_for_external` 拒，碰不到关着的会话的照旧 `session_not_found`；不是布尔的 `bad_params`。

use serde_json::{Value, json};

use miyu_kernel::event::{Body, Event, ToolStatus};
use miyu_kernel::origin::By;
use miyu_session::testkit::{Play, Script};
use miyu_store::log::read_events;

use crate::support::extensions::*;
use crate::support::served::{replies, served_core};
use crate::support::*;

/// 桥登记的一件要执行命令的工具：哪个场所都给。
fn tools() -> Value {
    json!({"tools": [{"name": "run", "description": "A test tool.", "input_schema": {"type": "object"},
                      "access": "execute", "venues": ["local", "group", "private"]}]})
}

/// 群友说的一句：照它开一轮。
const MEMBER: &str =
    r#"ask:session.send:{"session":"{session}","text":"跑一下","as":{"external":"qq:20002"}}"#;

/// 每一轮：调一次 `run`，说完。
fn script(turns: usize) -> Script {
    Script::new((0..turns).flat_map(|_| [Play::calls(&[("run", "{}")]), Play::Says("好。")]))
}

/// 日志里每次调用的结果怎样，照先后。
fn statuses(log: &[Event]) -> Vec<ToolStatus> {
    log.iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => Some(result.status.clone()),
            _ => None,
        })
        .collect()
}

/// 日志里换沙盒开关的那几条：换成什么、谁换的是不是桥 `bridge`。
fn switched(log: &[Event], bridge: &str) -> Vec<(bool, bool)> {
    log.iter()
        .filter_map(|event| match &event.body {
            Body::PolicyChanged(changed) => changed.sandbox.map(|on| {
                let by_bridge =
                    matches!(&event.by, By::Module(module) if module.id.as_str() == bridge);
                (on, by_bridge)
            }),
            _ => None,
        })
        .collect()
}

/// 扩展记下的 `tool.call` 有几条。
fn tool_calls(path: &std::path::Path) -> usize {
    read(path)
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["method"] == "tool.call")
        .count()
}

#[tokio::test]
async fn a_found_venue_session_takes_the_sandbox_switch_reported_now() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "bridge");
    let first = home.work.join("first-turn-checked");
    let group = r#"{"venue":"qq:group:5","kind":"group"}"#;
    let off = r#"{"venue":"qq:group:5","kind":"group","sandbox":false}"#;
    install_serving(
        &home,
        "bridge",
        &program.name(),
        &steps(&[
            &step,
            "hello",
            &format!("ask:provide:{}", tools()),
            &format!("ask:venue.session:{group}"),
            MEMBER,
            &format!("pause:{}", first.display()),
            &format!("ask:venue.session:{off}"),
            // 再报一样的、不报的：照记过的，什么都不记。
            &format!("ask:venue.session:{off}"),
            &format!("ask:venue.session:{group}"),
            MEMBER,
            "serve",
        ]),
        "always",
        true,
    );
    let _core = served_core(&home, &script(2));
    let got = replies(&path, 4).await;
    let session = got[2]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();
    assert_eq!(got[2]["result"]["created"], true, "{got:?}");
    let groups = dir(&home, &session);
    until_turns_in(&groups, 1).await;
    let log = read_events(&groups).expect("读得了");
    assert_eq!(
        statuses(&log),
        [ToolStatus::Denied],
        "沙盒开着：群友叫的照关着"
    );
    std::fs::write(&first, "").expect("写得进");

    let got = replies(&path, 8).await;
    for found in &got[4..7] {
        assert_eq!(
            found["result"],
            json!({"session": session, "created": false}),
            "{got:?}"
        );
    }
    until_turns_in(&groups, 2).await;
    let log = read_events(&groups).expect("读得了");
    assert_eq!(
        statuses(&log),
        [ToolStatus::Denied, ToolStatus::Ok],
        "关掉以后群友叫的一轮照级别跑"
    );
    assert_eq!(tool_calls(&path), 1, "交到了扩展手里");
    assert_eq!(
        switched(&log, "bridge"),
        [(false, true)],
        "只记一次，记成桥"
    );
}

#[tokio::test]
async fn the_bridge_switches_the_sandbox_through_configure_and_nobody_else_can() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "bridge");
    let checked = home.work.join("refusals-checked");
    let configure = |sandbox: &str| {
        format!(r#"ask:session.configure:{{"session":"{{session}}","sandbox":{sandbox}}}"#)
    };
    install_serving(
        &home,
        "bridge",
        &program.name(),
        &steps(&[
            &step,
            "hello",
            &format!("ask:provide:{}", tools()),
            // 主人本人的私聊本来就照级别跑：桥写了不理。
            r#"ask:venue.session:{"venue":"qq:private:10001","kind":"private","peer":"qq:10001","sandbox":false}"#,
            &configure("false"),
            r#"ask:venue.session:{"venue":"qq:group:6","kind":"group"}"#,
            &configure("false"),
            &configure("false"),
            &configure(r#""no""#),
            &format!("pause:{}", checked.display()),
            MEMBER,
            "serve",
        ]),
        "always",
        true,
    );
    let core = served_core(&home, &script(1));
    let got = replies(&path, 8).await;
    let private = got[2]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();
    assert_eq!(got[3]["result"], json!({}), "{got:?}");
    let group = got[4]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();
    assert_eq!(got[5]["result"], json!({}), "{got:?}");
    assert_eq!(got[6]["result"], json!({}), "{got:?}");
    assert_eq!(reason(&got[7]), Some("bad_params"), "{got:?}");
    let log = read_events(&dir(&home, &private)).expect("读得了");
    let Body::SessionCreated(created) = &log[0].body else {
        panic!("第 1 条是造会话");
    };
    assert!(
        !created.confined && created.sandbox,
        "主人本人的私聊不理：{created:?}"
    );
    assert_eq!(switched(&log, "bridge"), [], "{log:?}");

    // 人的头：关着的群会话碰不到；本机的会话、主人本人的私聊照没批 `act_for_external` 拒，什么都不记。
    let mut client = Client::connect(core.clone());
    client.hello().await;
    let local = client.create("c1", "~").await;
    for (id, method, params, why) in [
        (
            "h1",
            "session.configure",
            json!({"session": group, "sandbox": true}),
            "session_not_found",
        ),
        (
            "h2",
            "session.configure",
            json!({"session": local, "sandbox": false}),
            "needs_approval",
        ),
        (
            "h3",
            "session.configure",
            json!({"session": private, "sandbox": false}),
            "needs_approval",
        ),
        (
            "h4",
            "venue.session",
            json!({"venue": "qq:private:10001", "kind": "private", "peer": "qq:10001", "sandbox": false}),
            "needs_approval",
        ),
    ] {
        let reply = client.call(id, method, params).await;
        assert_eq!(reason(&reply), Some(why), "{id}：{reply}");
    }
    let log = read_events(&dir(&home, &local)).expect("读得了");
    assert_eq!(switched(&log, "bridge"), [], "{log:?}");
    std::fs::write(&checked, "").expect("写得进");

    let groups = dir(&home, &group);
    until_turns_in(&groups, 1).await;
    let log = read_events(&groups).expect("读得了");
    assert_eq!(statuses(&log), [ToolStatus::Ok], "群友叫的一轮照级别跑");
    assert_eq!(tool_calls(&path), 1, "交到了扩展手里");
    assert_eq!(
        switched(&log, "bridge"),
        [(false, true)],
        "只记一次，记成桥"
    );
}
