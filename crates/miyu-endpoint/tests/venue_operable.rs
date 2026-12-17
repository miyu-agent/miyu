//! 关着、沙盒开关关掉了的场所会话，人的头当清单声明的主人操作（施工 VL-4，`internal/blueprint/venues.md`「主人的头在场所会话里」）：
//! 清单既声明了 `[connection] sessions` 又声明了这个平台上的 `owner` 的，关起来的会话只要沙盒开关这一刻关着，人的头说话、说命令、
//! 换配置、改名、删都成，说的话记成桥报那个主人的样子（外部身份带 `owner`）；列表那一项跟着开关写不写 `operable`，桥换开关时
//! 推一条 `sessions.changed`。开关开回来照旧只读；没声明主人的平台关了开关也照旧只读；沙盒开关照旧只有桥写得了。

use std::time::Duration;

use serde_json::{Value, json};

use miyu_kernel::event::Body;
use miyu_kernel::origin::{By, Role};
use miyu_session::testkit::{Play, Script};

use crate::support::extensions::*;
use crate::support::served::{replies, served_core};
use crate::support::*;

/// 接 `platform` 的桥 `id`，程序是 `program`，照 `steps` 一步步做；清单另写 `sessions`，`owner` 不是空的再写主人。
fn bridge_on(
    home: &Home,
    (id, program): (&str, &Program),
    platform: &str,
    owner: Option<&str>,
    steps: &[String],
) {
    install_bridge_on(home, id, &program.name(), steps, "always", Some(platform));
    let path = format!("opt/{id}/package.toml");
    let mut manifest = std::fs::read_to_string(home.root.path().join(&path)).expect("写过清单");
    manifest.push_str("sessions = { en = \"Rooms\" }\n");
    if let Some(owner) = owner {
        manifest.push_str(&format!("owner = \"{owner}\"\n"));
    }
    home.write(&path, &manifest);
}

/// 列表里会话 `session` 那一项；没有的是空的。
fn item<'a>(listed: &'a Value, session: &str) -> Option<&'a Value> {
    listed["result"]["sessions"]
        .as_array()
        .expect("是列表")
        .iter()
        .find(|one| one["session"] == session)
}

/// 订了会话列表的 `watcher` 等到会话 `session` 那一项写不写 `operable` 是 `operable` 的推送。
async fn pushed(watcher: &mut Client, session: &str, operable: bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let push = watcher
            .next_within(left)
            .await
            .unwrap_or_else(|| panic!("等不到 operable={operable} 的推送"));
        if push["method"] == "sessions.changed"
            && push["params"]["session"] == session
            && push["params"]["entry"].get("operable").is_some() == operable
        {
            return;
        }
    }
}

#[tokio::test]
async fn the_head_operates_a_confined_venue_while_its_sandbox_is_off() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "live");
    let (on, off) = (home.work.join("switch-on"), home.work.join("switch-off"));
    let configure = |sandbox: bool| {
        format!(r#"ask:session.configure:{{"session":"{{session}}","sandbox":{sandbox}}}"#)
    };
    let steps = steps(&[
        &step,
        "hello",
        r#"ask:venue.session:{"venue":"live:room1","kind":"group","sandbox":false}"#,
        &format!("pause:{}", on.display()),
        &configure(true),
        &format!("pause:{}", off.display()),
        &configure(false),
        "serve",
    ]);
    bridge_on(
        &home,
        ("live", &program),
        "live",
        Some("live:owner"),
        &steps,
    );
    let script = Script::new([Play::Says("在。"), Play::Says("在。")]);
    let core = served_core(&home, &script);
    let got = replies(&path, 2).await;
    let session = got[1]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();
    let Body::SessionCreated(created) = &home.log(&session)[0].body else {
        panic!("第 1 条是造会话");
    };
    assert!(created.confined && !created.sandbox, "{created:?}");

    let mut watcher = Client::connect(core.clone());
    watcher.hello().await;
    watcher
        .call("w1", "subscribe", json!({"stream": "sessions"}))
        .await;
    let mut client = Client::connect(core);
    client.hello().await;

    // 说话：记成桥报那个主人的样子，外部身份带 `owner`，不是本人。
    let said = client.say("s1", &session, "在吗").await;
    assert!(said.get("error").is_none(), "{said}");
    home.until_turns(&session, 1).await;
    let by = home
        .log(&session)
        .into_iter()
        .find(|event| matches!(event.body, Body::MessageUser(_)))
        .map(|event| event.by)
        .expect("记了那句话");
    assert!(
        matches!(&by, By::External(external) if external.owner
            && external.id.as_str() == "live:owner"
            && external.role == Some(Role::Member)
            && !external.trusted),
        "{by:?}"
    );
    // 下一次请求里是群里的一行，写明是主人说的、没有平台编号（施工 VL-5）。
    let request = format!("{:?}", script.requests()[0].1.messages);
    assert!(
        request.contains(r#"text: "["#) && request.contains("] live:owner (owner): 在吗\""),
        "{request}"
    );
    let listed = client.call("l1", "session.list", json!({})).await;
    let mine = item(&listed, &session).unwrap_or_else(|| panic!("列进来：{listed}"));
    assert_eq!(mine["operable"], true, "{mine}");

    // 命令、命令目录、换配置、改名都成；沙盒开关照旧只有桥写得了。
    let ran = client
        .call(
            "r1",
            "command.run",
            json!({"session": session, "text": "/clear"}),
        )
        .await;
    assert_eq!(ran["result"]["command"], "clear", "{ran}");
    let catalog = client
        .call("k1", "command.catalog", json!({"session": session}))
        .await;
    assert!(catalog.get("error").is_none(), "{catalog}");
    let configured = client
        .call(
            "c1",
            "session.configure",
            json!({"session": session, "context": 100_000}),
        )
        .await;
    assert!(configured.get("error").is_none(), "{configured}");
    let renamed = client
        .call(
            "m1",
            "session.set_meta",
            json!({"session": session, "title": "直播间"}),
        )
        .await;
    assert!(renamed.get("error").is_none(), "{renamed}");
    let refused = client
        .call(
            "c2",
            "session.configure",
            json!({"session": session, "sandbox": true}),
        )
        .await;
    assert_eq!(reason(&refused), Some("needs_approval"), "{refused}");
    let shell = client
        .call(
            "s2",
            "session.send",
            json!({"session": session, "text": "ls", "shell": true}),
        )
        .await;
    assert_eq!(reason(&shell), Some("shell_not_allowed"), "{shell}");

    // 桥把开关开回来：推一条不写 `operable` 的，人的头照旧只读。
    std::fs::write(&on, "").expect("写得进");
    pushed(&mut watcher, &session, false).await;
    for (id, method, params) in [
        (
            "s3",
            "session.send",
            json!({"session": session, "text": "在吗"}),
        ),
        (
            "r2",
            "command.run",
            json!({"session": session, "text": "/clear"}),
        ),
        ("d1", "session.delete", json!({"session": session})),
    ] {
        let reply = client.call(id, method, params).await;
        assert_eq!(reason(&reply), Some("session_not_found"), "{id}：{reply}");
    }
    let listed = client.call("l2", "session.list", json!({})).await;
    let mine = item(&listed, &session).unwrap_or_else(|| panic!("照旧列着：{listed}"));
    assert!(mine.get("operable").is_none(), "{mine}");

    // 再关掉：推一条写 `operable` 的，删得了。
    std::fs::write(&off, "").expect("写得进");
    pushed(&mut watcher, &session, true).await;
    let deleted = client
        .call("d2", "session.delete", json!({"session": session}))
        .await;
    assert!(deleted.get("error").is_none(), "{deleted}");
}

/// 没声明主人的平台：沙盒开关关掉了，人的头照旧只读。
#[tokio::test]
async fn without_a_declared_owner_the_head_still_only_reads() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "rooms");
    let steps = steps(&[
        &step,
        "hello",
        r#"ask:venue.session:{"venue":"rooms:7","kind":"group","sandbox":false}"#,
        "serve",
    ]);
    bridge_on(&home, ("rooms", &program), "rooms", None, &steps);
    let core = served_core(&home, &Script::new([]));
    let got = replies(&path, 2).await;
    let session = got[1]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();
    let mut client = Client::connect(core);
    client.hello().await;
    for (id, method, params) in [
        (
            "s1",
            "session.send",
            json!({"session": session, "text": "在吗"}),
        ),
        (
            "r1",
            "command.run",
            json!({"session": session, "text": "/clear"}),
        ),
        ("d1", "session.delete", json!({"session": session})),
    ] {
        let reply = client.call(id, method, params).await;
        assert_eq!(reason(&reply), Some("session_not_found"), "{id}：{reply}");
    }
}

/// 封存了的支线（施工 VL-5）：桥照 `seal_after: 1` 分出来的支线跑完一轮就封存，列表那一项不再写 `operable`，封存时推一条；
/// 没封存的父会话照旧写。
#[tokio::test]
async fn a_sealed_fork_is_not_operable() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "live");
    let steps = steps(&[
        &step,
        "hello",
        r#"ask:venue.session:{"venue":"live:room1","kind":"group","sandbox":false}"#,
        r#"ask:session.fork:{"session":"{session}","seal_after":1}"#,
        "serve",
    ]);
    bridge_on(
        &home,
        ("live", &program),
        "live",
        Some("live:owner"),
        &steps,
    );
    let script = Script::new([Play::Says("在。"), Play::Says("在。")]);
    let core = served_core(&home, &script);
    let got = replies(&path, 3).await;
    let session = got[1]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();
    let fork = got[2]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();

    let mut watcher = Client::connect(core.clone());
    watcher.hello().await;
    watcher
        .call("w1", "subscribe", json!({"stream": "sessions"}))
        .await;
    let mut client = Client::connect(core);
    client.hello().await;
    let said = client.say("s1", &session, "在吗").await;
    assert!(said.get("error").is_none(), "{said}");
    home.until_turns(&session, 1).await;

    // 支线说一句、跑完一轮就封存：推一条不写 `operable` 的，之后什么都发不进。
    let said = client.say("s2", &fork, "在吗").await;
    assert!(said.get("error").is_none(), "{said}");
    pushed(&mut watcher, &fork, false).await;
    assert!(
        home.log(&fork)
            .iter()
            .any(|event| matches!(event.body, Body::SessionSealed(_))),
        "封存了"
    );
    let refused = client.say("t1", &fork, "还在吗").await;
    assert_eq!(reason(&refused), Some("session_sealed"), "{refused}");

    let listed = client.call("l1", "session.list", json!({})).await;
    let parent = item(&listed, &session).unwrap_or_else(|| panic!("列进来：{listed}"));
    assert_eq!(parent["operable"], true, "{parent}");
    let sealed = item(&listed, &fork).unwrap_or_else(|| panic!("支线列进来：{listed}"));
    assert_eq!(sealed["parent"], session.as_str(), "{sealed}");
    assert!(sealed.get("operable").is_none(), "{sealed}");
}
