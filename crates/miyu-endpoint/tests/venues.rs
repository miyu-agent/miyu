//! 场所会话与外部身份（施工 O-3，`internal/blueprint/venues.md`）：主人对应表认出私聊里的本人；`venue.session` 造、找回（核心重启
//! 以后照样）、参数不对、不是平台桥的回 `needs_approval`（没批 `act_for_external`，施工 SU-4 中起）；`as` 记成本人（带 `via`）或者外部身份（带 `owner`、`role`）；
//! 本机的会话不收 `as`，场所会话只收带 `as` 的；场所会话不进 `session.list`、会话列表的推送；同一个命令编号再发只生效一次。

use std::time::Duration;

use serde_json::{Value, json};

use miyu_kernel::event::Body;
use miyu_kernel::origin::{By, External, Person, Role};
use miyu_session::testkit::{Play, Script};

use miyu_tool::Catalog;

use crate::support::deleting::base_tools;
use crate::support::venues::bound_core;
use crate::support::*;

/// 照对应表起来的核心（`support::venues`），连上、握手。
async fn connected(home: &Home, script: &Script) -> Client {
    connected_with(home, script, Catalog::default()).await
}

/// 同 [`connected`]，工具目录是 `tools`。
async fn connected_with(home: &Home, script: &Script, tools: Catalog) -> Client {
    let mut client = Client::connect(bound_core(home, script, tools));
    client.hello().await;
    client
}

async fn venue(client: &mut Client, id: &str, params: Value) -> Value {
    client.call(id, "venue.session", params).await
}

fn private(peer: &str) -> Value {
    json!({"venue": format!("qq:private:{}", &peer[3..]), "kind": "private", "peer": peer})
}

/// 日志里 `message.user` 的 `by`，照先后。
fn speakers(home: &Home, session: &str) -> Vec<By> {
    home.log(session)
        .into_iter()
        .filter(|event| matches!(event.body, Body::MessageUser(_)))
        .map(|event| event.by)
        .collect()
}

async fn send(client: &mut Client, id: &str, params: Value) -> Value {
    client.call(id, "session.send", params).await
}

#[tokio::test]
async fn the_owners_private_chat_is_found_again_and_kept_off_the_local_list() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    let made = venue(&mut client, "v1", private("qq:10001")).await;
    assert_eq!(made["result"]["created"], true, "{made}");
    let session = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let again = venue(&mut client, "v2", private("qq:10001")).await;
    assert_eq!(
        again["result"],
        json!({"session": session, "created": false})
    );
    let listed = client.call("l1", "session.list", json!({})).await;
    assert_eq!(
        listed["result"]["sessions"],
        json!([]),
        "场所会话不在本机的列表里"
    );
    // 核心重启以后照索引找回同一个。
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    let again = venue(&mut client, "v3", private("qq:10001")).await;
    assert_eq!(
        again["result"],
        json!({"session": session, "created": false})
    );
}

#[tokio::test]
async fn venues_from_a_non_bridge_and_bad_params_are_refused() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    for (n, params) in [
        private("qq:20002"),
        private("qq:10003"),
        json!({"venue": "qq:group:1", "kind": "group"}),
    ]
    .into_iter()
    .enumerate()
    {
        let reply = venue(&mut client, &format!("n{n}"), params).await;
        assert_eq!(reason(&reply), Some("needs_approval"), "{reply}");
    }
    for (n, params) in [
        json!({"venue": "qq:private:1", "kind": "private"}),
        json!({"venue": "qq:group:1", "kind": "group", "peer": "qq:1"}),
        json!({"venue": "qq:group:1", "kind": "room"}),
        json!({"venue": "", "kind": "group"}),
    ]
    .into_iter()
    .enumerate()
    {
        let reply = venue(&mut client, &format!("b{n}"), params).await;
        assert_eq!(reason(&reply), Some("bad_params"), "{reply}");
    }
    let listed = client.call("l1", "session.list", json!({})).await;
    assert_eq!(listed["result"]["sessions"], json!([]), "什么都没造");
}

#[tokio::test]
async fn who_speaks_in_a_venue_session() {
    let home = Home::new();
    let script = Script::new([Play::Says("在。"), Play::Says("嗯。"), Play::Says("好。")]);
    let mut client = connected(&home, &script).await;
    let made = venue(&mut client, "v1", private("qq:10001")).await;
    let session = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let reply = send(
        &mut client,
        "s0",
        json!({"session": session, "text": "在吗"}),
    )
    .await;
    assert_eq!(
        reason(&reply),
        Some("venue_session"),
        "不带 as 的不收：{reply}"
    );
    // 人用 `!` 打的命令（施工 SH-1 上）：场所会话不收，带不带 as 都一样。
    for (id, params) in [
        (
            "x1",
            json!({"session": session, "text": "ls", "shell": true}),
        ),
        (
            "x2",
            json!({"session": session, "text": "ls", "shell": true, "as": {"external": "qq:10001"}}),
        ),
    ] {
        let reply = send(&mut client, id, params).await;
        assert_eq!(reason(&reply), Some("shell_not_allowed"), "{reply}");
    }
    let reply = send(
        &mut client,
        "s1",
        json!({"session": session, "text": "在吗", "as": {"external": "qq:10001"}}),
    )
    .await;
    assert!(reply["result"]["events"].is_array(), "{reply}");
    home.until_turns(&session, 1).await;
    // 一句说完了再发下一句：还没回字时来的会撤掉重发、并进那一轮（施工 4-15），这里要的是三轮各一个说话的人。
    for (turns, id, speaker) in [
        (2, "s2", json!({"external": "qq:20002"})),
        (3, "s3", json!({"external": "qq:10003", "role": "manager"})),
    ] {
        let reply = send(
            &mut client,
            id,
            json!({"session": session, "text": "hi", "as": speaker}),
        )
        .await;
        assert!(reply["result"]["events"].is_array(), "{reply}");
        home.until_turns(&session, turns).await;
    }
    let venue = miyu_kernel::id::VenueId::parse("qq:private:10001").expect("合写法");
    let owner = Person {
        via: Some(miyu_kernel::id::ExternalId::parse("qq:10001").expect("合写法")),
        head: None,
    };
    assert_eq!(
        speakers(&home, &session),
        [
            By::Person(owner),
            By::External(External {
                venue: venue.clone(),
                id: miyu_kernel::id::ExternalId::parse("qq:20002").expect("合写法"),
                owner: false,
                role: Some(Role::Member),
                trusted: false,
            }),
            By::External(External {
                venue,
                id: miyu_kernel::id::ExternalId::parse("qq:10003").expect("合写法"),
                owner: false,
                role: Some(Role::Manager),
                trusted: false,
            }),
        ],
        "对着不存在的账号的照没写"
    );
}

#[tokio::test]
async fn local_sessions_do_not_take_as_and_as_does_not_mix_with_from() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    let work = home.work.to_string_lossy().into_owned();
    let local = client.create("c1", &work).await;
    let reply = send(
        &mut client,
        "s1",
        json!({"session": local, "text": "hi", "as": {"external": "qq:10001"}}),
    )
    .await;
    assert_eq!(reason(&reply), Some("bad_params"), "{reply}");
    let made = venue(&mut client, "v1", private("qq:10001")).await;
    assert_eq!(
        made["result"]["created"], true,
        "本机的会话不当成场所会话找回：{made}"
    );
    let session = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let reply = send(
        &mut client,
        "s2",
        json!({"session": session, "text": "hi", "as": {"external": "qq:10001"}, "from": "x"}),
    )
    .await;
    assert_eq!(reason(&reply), Some("bad_params"), "{reply}");
    assert!(speakers(&home, &session).is_empty(), "什么都没送");
}

/// `as` 的 `trusted`（施工 SEC-9）：外部身份照记，不是布尔的 `bad_params`、什么都不记；没关起来的私聊里对应表认出的本人照旧记成
/// 本人，不带它。
#[tokio::test]
async fn as_trusted_is_kept_on_externals_and_not_on_the_owner() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    let made = venue(&mut client, "v1", private("qq:10001")).await;
    let session = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let heard = |msg: &str, speaker: Value| json!({"session": session, "text": "hi", "as": speaker, "venue": {"msg": msg, "ambient": true}});
    for (id, speaker) in [
        ("t1", json!({"external": "qq:10001", "trusted": true})),
        ("t2", json!({"external": "qq:20002", "trusted": true})),
        ("t3", json!({"external": "qq:20003", "trusted": false})),
    ] {
        let reply = send(&mut client, id, heard(id, speaker)).await;
        assert!(reply["result"]["events"].is_array(), "{reply}");
    }
    let reply = send(
        &mut client,
        "t4",
        heard("t4", json!({"external": "qq:20004", "trusted": "yes"})),
    )
    .await;
    assert_eq!(reason(&reply), Some("bad_params"), "{reply}");
    let venue = miyu_kernel::id::VenueId::parse("qq:private:10001").expect("合写法");
    let external = |id: &str, trusted: bool| {
        By::External(External {
            venue: venue.clone(),
            id: miyu_kernel::id::ExternalId::parse(id).expect("合写法"),
            owner: false,
            role: Some(Role::Member),
            trusted,
        })
    };
    let owner = Person {
        via: Some(miyu_kernel::id::ExternalId::parse("qq:10001").expect("合写法")),
        head: None,
    };
    assert_eq!(
        speakers(&home, &session),
        [
            By::Person(owner),
            external("qq:20002", true),
            external("qq:20003", false),
        ]
    );
}

#[tokio::test]
async fn the_same_command_id_counts_once_even_after_a_restart() {
    let home = Home::new();
    let script = Script::new([Play::Says("在。")]);
    let mut client = connected(&home, &script).await;
    let made = venue(&mut client, "v1", private("qq:10001")).await;
    let session = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let said = json!({"session": session, "text": "在吗", "as": {"external": "qq:10001"}});
    let first = send(&mut client, "qq:bot:msg-1", said.clone()).await;
    home.until_turns(&session, 1).await;
    let again = send(&mut client, "qq:bot:msg-1", said.clone()).await;
    assert_eq!(
        again["result"]["events"], first["result"]["events"],
        "{again}"
    );
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    let again = send(&mut client, "qq:bot:msg-1", said).await;
    // 重启以后回应和头一次一样（施工 2-1 补统一了）。
    assert_eq!(
        again["result"]["events"], first["result"]["events"],
        "重启以后照样认得：{again}"
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(speakers(&home, &session).len(), 1, "只记了一次");
}

#[tokio::test]
async fn venue_sessions_are_not_pushed_to_the_local_list() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    let reply = client
        .call("w1", "subscribe", json!({"stream": "sessions"}))
        .await;
    assert_eq!(reply["result"]["sessions"], json!([]), "{reply}");
    let request = json!({"jsonrpc": "2.0", "id": "v1", "method": "venue.session", "params": private("qq:10001")});
    client.line(&request.to_string()).await;
    let (mut pushed, _) = client.until_reply("v1").await;
    let work = home.work.to_string_lossy().into_owned();
    let request =
        json!({"jsonrpc": "2.0", "id": "c1", "method": "session.create", "params": {"cwd": work}});
    client.line(&request.to_string()).await;
    let (before, reply) = client.until_reply("c1").await;
    pushed.extend(before);
    let local = reply["result"]["session"].clone();
    // 推来的只有本机的那一个：造它的推送可能在回应前面，也可能在后面。
    if pushed.is_empty() {
        pushed.push(client.next().await.expect("推了"));
    }
    let sessions: Vec<&Value> = pushed
        .iter()
        .filter(|push| push["method"] == "sessions.changed")
        .map(|push| &push["params"]["session"])
        .collect();
    assert_eq!(sessions, [&local], "{pushed:?}");
}

/// 她用 `sessions` 列会话时，场所会话不在里面，`history` 也就认不出它（施工 O-3）。
#[tokio::test]
async fn her_sessions_tool_does_not_list_venue_sessions() {
    let home = Home::new();
    let script = Script::new([Play::calls(&[("sessions", "{}")]), Play::Says("好。")]);
    let mut client = connected_with(&home, &script, base_tools()).await;
    let made = venue(&mut client, "v1", private("qq:10001")).await;
    let venue_session = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let work = home.work.to_string_lossy().into_owned();
    let local = client.create("c1", &work).await;
    client.say("s1", &local, "列一下").await;
    home.until_turns(&local, 1).await;
    let listed = home
        .log(&local)
        .into_iter()
        .find_map(|event| match event.body {
            Body::ToolResult(result) => Some(format!("{:?}", result.blocks)),
            _ => None,
        })
        .expect("调了 sessions");
    let short = miyu_kernel::id::SessionId::parse(&venue_session)
        .expect("合写法")
        .short()
        .to_string();
    assert!(!listed.contains(&short), "场所会话不列：{listed}");
}

/// `fresh: true` 不找已有的，另造一个新的（施工 YC-6补）：最新的场所会话日志坏了（`session_read_only`），桥照它另开一个；之后照常
/// 找回的是新的，旧的照旧在。
#[tokio::test]
async fn a_fresh_venue_session_replaces_the_one_found_from_then_on() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = connected(&home, &script).await;
    let old = venue(&mut client, "v1", private("qq:10001")).await;
    let old = old["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let mut fresh = private("qq:10001");
    fresh["fresh"] = json!(true);
    let made = venue(&mut client, "v2", fresh).await;
    assert_eq!(made["result"]["created"], true, "{made}");
    let new = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    assert_ne!(new, old, "另造了一个");
    let found = venue(&mut client, "v3", private("qq:10001")).await;
    assert_eq!(
        found["result"]["session"],
        json!(new),
        "之后找回的是新的：{found}"
    );
    assert_eq!(found["result"]["created"], false, "{found}");
    assert!(
        home.root.sessions().expect("列得出").len() >= 2,
        "旧的照旧在"
    );
}

/// 场所的语音上限（施工 SD-1）：`venue.session` 的 `voice_max_ms` 记进 `session.created`，写 `0` 的不收；场所会话不带「这一轮的
/// 话从哪来」那几句（施工 VN-1：桥自己写了场所），回合开始没有那一块。
#[tokio::test]
async fn a_venue_voice_limit_is_recorded_and_no_channel_is_told() {
    let home = Home::new();
    let script = Script::new([Play::Says("在。")]);
    let mut client = connected(&home, &script).await;
    let mut zero = private("qq:10001");
    zero["voice_max_ms"] = json!(0);
    let refused = venue(&mut client, "v0", zero).await;
    assert_eq!(reason(&refused), Some("bad_params"), "{refused}");
    assert_eq!(
        refused["error"]["data"]["field"], "voice_max_ms",
        "{refused}"
    );
    let mut params = private("qq:10001");
    params["voice_max_ms"] = json!(60_000);
    let made = venue(&mut client, "v1", params).await;
    let session = made["result"]["session"]
        .as_str()
        .expect("有编号")
        .to_string();
    let log = home.log(&session);
    let Body::SessionCreated(created) = &log[0].body else {
        panic!("第 1 条是造会话");
    };
    assert_eq!(created.voice_max_ms, Some(60_000));
    send(
        &mut client,
        "s1",
        json!({"session": session, "text": "在吗", "as": {"external": "qq:10001"}}),
    )
    .await;
    home.until_turns(&session, 1).await;
    let told = home.log(&session).into_iter().any(|event| {
        matches!(&event.body, Body::ContextInjected(fact) if fact.kind.as_str() == "channel")
    });
    assert!(!told, "场所会话不说从哪来");
}
