//! 软件包声明了的场所会话列进会话列表（施工 VL-1，`internal/blueprint/venues.md`「会话列表里的场所会话」）：清单写了
//! `[connection] sessions` 的包，它的平台上的场所会话进 `session.list`、订阅的回应和 `sessions.changed`，带 `listed_by`；没声明的
//! 平台照旧不列。`package.list` 的 `connection.sessions` 是照连接的语言挑的组名。同时声明了 `owner` 的平台，人的头能当那个主人
//! 操作（VL-1 补）。没有过对话的场所会话不列、不推，来了第一句才推出来（施工 VL-3）。

use serde_json::{Value, json};

use miyu_kernel::event::Body;
use miyu_kernel::origin::By;
use miyu_session::testkit::{Play, Script};

use crate::support::served::served_core_with;
use crate::support::*;

/// 对应表认 `qq:10001`、`tg:1` 是主人（两边的私聊都不关，人的头造得了），界面是中文。
const CONFIG: &str = "[ui]\nlanguage = \"zh\"\n\n[external.bindings]\n\"qq:10001\" = \"owner\"\n\"tg:1\" = \"owner\"\n";

/// 一个平台桥 `id`，接 `platform`；`sessions` 是 `[connection] sessions` 那一行的值，`None` 不写。
fn bridge(id: &str, platform: &str, sessions: Option<&str>) -> String {
    let sessions = sessions.map_or_else(String::new, |names| format!("sessions = {names}\n"));
    format!(
        "[package]\nprotocol = [1, 1]\nname = {{ en = \"Bridge\" }}\n\n[command]\nname = \"{id}\"\nprogram = \"miyu-{id}\"\nabout = {{ en = \"Bridge\" }}\n\n[connection]\nplatform = \"{platform}\"\n{sessions}\n[process]\n"
    )
}

/// 装上声明了 `qq` 的 `qchat`、没声明 `tg` 的 `tchat`，起核心、连上、握手。模型照 `script` 答。
async fn connected(home: &Home, script: &Script) -> Client {
    home.write(
        "opt/qchat/package.toml",
        &bridge(
            "qchat",
            "qq",
            Some("{ en = \"QQ chats\", zh = \"QQ 聊天\" }"),
        ),
    );
    home.write("opt/tchat/package.toml", &bridge("tchat", "tg", None));
    let core = served_core_with(home, script, CONFIG);
    let mut client = Client::connect(core);
    client.hello().await;
    client
}

/// 造私聊 `venue`（对方 `peer`）的场所会话，交回编号。
async fn private(client: &mut Client, id: &str, venue: &str, peer: &str) -> String {
    let made = client
        .call(
            id,
            "venue.session",
            json!({"venue": venue, "kind": "private", "peer": peer}),
        )
        .await;
    made["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("造了会话：{made}"))
        .to_string()
}

/// 在场所会话 `session` 里代表对应表里的主人 `external` 说一句，等那一轮答完（施工 VL-3：有过对话才列）。
async fn spoken(client: &mut Client, home: &Home, id: &str, session: &str, external: &str) {
    let said = client
        .call(
            id,
            "session.send",
            json!({"session": session, "text": "在吗", "as": {"external": external}}),
        )
        .await;
    assert!(said.get("error").is_none(), "{said}");
    home.until_turns(session, 1).await;
}

/// 列表里会话 `session` 那一项；没有的是空的。
fn item<'a>(sessions: &'a Value, session: &str) -> Option<&'a Value> {
    sessions
        .as_array()
        .expect("是列表")
        .iter()
        .find(|one| one["session"] == session)
}

#[tokio::test]
async fn declared_venue_sessions_are_listed_with_who_listed_them() {
    let home = Home::new();
    let script = Script::new([Play::Says("在。"), Play::Says("在。")]);
    let mut client = connected(&home, &script).await;
    let qq = private(&mut client, "v1", "qq:private:10001", "qq:10001").await;
    let tg = private(&mut client, "v2", "tg:private:1", "tg:1").await;
    let local = client.create("c1", &home.work.to_string_lossy()).await;
    // 还没有过对话的不列（施工 VL-3）：本机的空会话照列。
    let quiet = client.call("l0", "session.list", json!({})).await;
    assert!(
        item(&quiet["result"]["sessions"], &qq).is_none(),
        "没说过话的不列：{quiet}"
    );
    assert!(
        item(&quiet["result"]["sessions"], &local).is_some(),
        "{quiet}"
    );
    let subscribed = client
        .call("w0", "subscribe", json!({"stream": "sessions"}))
        .await;
    assert!(
        item(&subscribed["result"]["sessions"], &qq).is_none(),
        "{subscribed}"
    );
    let left = client
        .call("u0", "unsubscribe", json!({"stream": "sessions"}))
        .await;
    assert!(left.get("error").is_none(), "{left}");
    spoken(&mut client, &home, "s1", &qq, "qq:10001").await;
    spoken(&mut client, &home, "s2", &tg, "tg:1").await;
    let listed = client.call("l1", "session.list", json!({})).await;
    let sessions = &listed["result"]["sessions"];
    let shown = item(sessions, &qq).unwrap_or_else(|| panic!("声明了的平台列进来：{listed}"));
    assert_eq!(shown["listed_by"], "qchat", "{shown}");
    assert!(item(sessions, &tg).is_none(), "没声明的平台不列：{listed}");
    let mine = item(sessions, &local).expect("本机的照列");
    assert!(mine.get("listed_by").is_none(), "本机的不写：{mine}");
    let subscribed = client
        .call("w1", "subscribe", json!({"stream": "sessions"}))
        .await;
    let snapshot = &subscribed["result"]["sessions"];
    assert_eq!(
        item(snapshot, &qq).map(|one| one["listed_by"].clone()),
        Some(json!("qchat")),
        "订阅的回应同一份：{subscribed}"
    );
    assert!(item(snapshot, &tg).is_none(), "{subscribed}");
}

#[tokio::test]
async fn declared_venue_sessions_are_pushed_and_others_are_not() {
    let home = Home::new();
    let script = Script::new([Play::Says("在。"), Play::Says("在。")]);
    let mut client = connected(&home, &script).await;
    let reply = client
        .call("w1", "subscribe", json!({"stream": "sessions"}))
        .await;
    assert_eq!(reply["result"]["sessions"], json!([]), "{reply}");
    let qq = private(&mut client, "v1", "qq:private:10001", "qq:10001").await;
    let tg = private(&mut client, "v2", "tg:private:1", "tg:1").await;
    spoken(&mut client, &home, "s1", &qq, "qq:10001").await;
    spoken(&mut client, &home, "s2", &tg, "tg:1").await;
    let work = home.work.to_string_lossy().into_owned();
    let request =
        json!({"jsonrpc": "2.0", "id": "c1", "method": "session.create", "params": {"cwd": work}});
    client.line(&request.to_string()).await;
    let (mut pushed, reply) = client.until_reply("c1").await;
    let local = reply["result"]["session"].clone();
    // 推送照报的先后一条条算：本机那一个推到了，前面两个场所会话的也都算过了。
    while !pushed
        .iter()
        .any(|push| push["method"] == "sessions.changed" && push["params"]["session"] == local)
    {
        pushed.push(client.next().await.expect("推了"));
    }
    let entries: Vec<(&Value, &Value)> = pushed
        .iter()
        .filter(|push| push["method"] == "sessions.changed")
        .map(|push| {
            (
                &push["params"]["session"],
                &push["params"]["entry"]["listed_by"],
            )
        })
        .collect();
    assert!(
        entries
            .iter()
            .any(|(session, by)| *session == &json!(qq) && *by == &json!("qchat")),
        "声明了的推、带 listed_by：{pushed:?}"
    );
    // 造出来、还没有过对话的那一刻不推（施工 VL-3）：推出来的每一条都已经有第一句话了。
    assert!(
        pushed
            .iter()
            .filter(|push| push["params"]["session"] == json!(qq))
            .all(|push| push["params"]["entry"]["preview"].is_string()
                || push["params"]["entry"]["title"].is_string()),
        "没说过话的不推：{pushed:?}"
    );
    assert!(
        !entries.iter().any(|(session, _)| *session == &json!(tg)),
        "没声明的不推：{pushed:?}"
    );
}

#[tokio::test]
async fn package_list_names_the_session_group_in_the_connection_s_language() {
    let home = Home::new();
    let mut client = connected(&home, &Script::new([])).await;
    let listed = client.call("p1", "package.list", json!({})).await;
    let connection = |id: &str| {
        listed["result"]["packages"]
            .as_array()
            .and_then(|items| items.iter().find(|one| one["package"] == id))
            .unwrap_or_else(|| panic!("没有 {id}：{listed}"))["connection"]
            .clone()
    };
    assert_eq!(
        connection("qchat"),
        json!({"platform": "qq", "sessions": "QQ 聊天"}),
        "照连接的语言挑"
    );
    assert_eq!(
        connection("tchat"),
        json!({"platform": "tg"}),
        "没声明的不带"
    );
}

/// 清单既声明了 `sessions` 又声明了 `owner` 的平台（施工 VL-1 补）：人的头在它没关起来的场所会话里当那个主人说话、说命令、
/// 改名、删，列表那一项写 `operable`；只声明了 `sessions` 的平台照旧只读、`venue_session`。删了以后再找这个场所另造一个新的。
#[tokio::test]
async fn the_owner_s_head_operates_a_venue_whose_owner_is_declared() {
    let home = Home::new();
    home.write(
        "opt/vchat/package.toml",
        &bridge("vchat", "voice", Some("{ en = \"Voice\", zh = \"语音\" }"))
            .replace("\n\n[process]", "\nowner = \"voice:owner\"\n\n[process]"),
    );
    home.write(
        "opt/qchat/package.toml",
        &bridge("qchat", "qq", Some("{ en = \"QQ chats\" }")),
    );
    let script = Script::new([Play::Says("在。"), Play::Says("在。")]);
    let mut client = Client::connect(served_core_with(&home, &script, CONFIG));
    client.hello().await;
    let voice = private(&mut client, "v1", "voice:local", "voice:owner").await;
    let qq = private(&mut client, "v2", "qq:private:10001", "qq:10001").await;

    // 说话：记成本人、经那个主人的号认出来的，同桥带 `as` 报主人。有过对话才列（施工 VL-3）。
    let said = client.say("s1", &voice, "在吗").await;
    assert!(said.get("error").is_none(), "{said}");
    home.until_turns(&voice, 1).await;
    spoken(&mut client, &home, "s0", &qq, "qq:10001").await;
    let by = home
        .log(&voice)
        .into_iter()
        .find(|event| matches!(event.body, Body::MessageUser(_)))
        .map(|event| event.by)
        .expect("记了那句话");
    assert!(
        matches!(&by, By::Person(person) if person.via.as_ref().map(|id| id.as_str()) == Some("voice:owner")),
        "{by:?}"
    );

    let listed = client.call("l1", "session.list", json!({})).await;
    let sessions = &listed["result"]["sessions"];
    let mine = item(sessions, &voice).unwrap_or_else(|| panic!("列进来：{listed}"));
    assert_eq!(
        (&mine["listed_by"], &mine["operable"]),
        (&json!("vchat"), &json!(true)),
        "{mine}"
    );
    let theirs = item(sessions, &qq).unwrap_or_else(|| panic!("列进来：{listed}"));
    assert!(theirs.get("operable").is_none(), "只读的不写：{theirs}");

    let refused = client.say("s2", &qq, "在吗").await;
    assert_eq!(
        refused["error"]["data"]["reason"], "venue_session",
        "{refused}"
    );

    // 命令、命令目录。
    let cleared = client
        .call(
            "r1",
            "command.run",
            json!({"session": voice, "text": "/clear"}),
        )
        .await;
    assert_eq!(cleared["result"]["command"], "clear", "{cleared}");
    let refused = client
        .call(
            "r2",
            "command.run",
            json!({"session": qq, "text": "/clear"}),
        )
        .await;
    assert_eq!(
        refused["error"]["data"]["reason"], "venue_session",
        "{refused}"
    );
    let catalog = client
        .call("k1", "command.catalog", json!({"session": voice}))
        .await;
    assert!(
        catalog["result"]["commands"]
            .as_array()
            .is_some_and(|commands| commands.iter().any(|one| one["name"] == "clear")),
        "{catalog}"
    );
    let refused = client
        .call("k2", "command.catalog", json!({"session": qq}))
        .await;
    assert_eq!(
        refused["error"]["data"]["reason"], "venue_session",
        "{refused}"
    );

    // 会话表上的：改名、删；删了以后再找这个场所，另造一个新的。
    let renamed = client
        .call(
            "m1",
            "session.set_meta",
            json!({"session": voice, "title": "语音"}),
        )
        .await;
    assert!(renamed.get("error").is_none(), "{renamed}");
    let deleted = client
        .call("d1", "session.delete", json!({"session": voice}))
        .await;
    assert!(deleted.get("error").is_none(), "{deleted}");
    let again = client
        .call(
            "v3",
            "venue.session",
            json!({"venue": "voice:local", "kind": "private", "peer": "voice:owner"}),
        )
        .await;
    assert_eq!(again["result"]["created"], true, "{again}");
    assert_ne!(again["result"]["session"], json!(voice), "{again}");
}
