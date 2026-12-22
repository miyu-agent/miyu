//! 只读存档转成能接着聊的会话（施工 ARC-1，`internal/blueprint/protocol.md`「`session.unarchive`」）：真核心走一遍。转了以后说得了话、
//! 会话列表和再导出的清单都不再写存档，日志原来的一个字节不动；有头订阅着的收到 `resync`、不用等就能说话；重发、不是存档的是
//! 空操作，没有的 `session_not_found`；派出去的子会话一起转，转到一半的再转一次接着转完；通讯平台的会话存档拒 `archived`。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use miyu_kernel::event::Body;
use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};
use miyu_store::bundle::{MARKER, Marker, archived, marked};

use crate::support::deleting::{Router, agent, base_tools, started_child};
use crate::support::*;

pub(crate) fn place(home: &Home, session: &str) -> PathBuf {
    home.root
        .session_dir(&SessionId::parse(session).expect("合写法"))
}

pub(crate) fn segment(home: &Home, session: &str) -> Vec<u8> {
    std::fs::read(place(home, session).join("000000000001.jsonl")).expect("读得出")
}

/// 导出会话 `session` 到 `home.work` 下的 `name`。
async fn export(client: &mut Client, home: &Home, session: &str, name: &str) -> PathBuf {
    let out = home.work.join(name);
    let reply = client
        .call(
            &format!("e-{name}"),
            "session.export",
            json!({"session": session, "format": "bundle", "to": {"path": out}}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    out
}

/// 在 `home` 里跑一轮，导出，交回会话编号和包的位置。
pub(crate) async fn exported(home: &Home) -> (String, PathBuf) {
    let script = Script::new([Play::Says("好。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    client.say("s1", &session, "旧的一句话").await;
    home.until_turns(&session, 1).await;
    let bundle = export(&mut client, home, &session, "one.zip").await;
    (session, bundle)
}

pub(crate) async fn import_archive(client: &mut Client, id: &str, bundle: &Path) -> Value {
    let reply = client
        .call(
            id,
            "session.import",
            json!({"path": bundle, "archive": true}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    reply
}

/// 把会话 `session` 标成只读存档，像导进来的那样。
pub(crate) fn mark(home: &Home, session: &str) {
    let marker = Marker {
        archive: true,
        miyu: "test".to_string(),
        exported: "2026-12-22T00:00:00Z".to_string(),
        ..Marker::default()
    };
    let text = serde_json::to_vec(&marker).expect("写得成");
    std::fs::write(place(home, session).join(MARKER), text).expect("写得进");
}

async fn unarchive(client: &mut Client, id: &str, session: &str) -> (Vec<Value>, Value) {
    let request = json!({"jsonrpc": "2.0", "id": id, "method": "session.unarchive", "params": {"session": session}});
    client.line(&request.to_string()).await;
    client.until_reply(id).await
}

/// `session.list` 里会话 `session` 的那一项。
pub(crate) async fn listed(client: &mut Client, id: &str, session: &str) -> Value {
    let reply = client.call(id, "session.list", json!({})).await;
    reply["result"]["sessions"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .iter()
        .find(|item| item["session"] == json!(session))
        .cloned()
        .unwrap_or_else(|| panic!("列得出 {session}：{reply}"))
}

/// 包 `bundle` 的清单里会话 `session` 的那一项。
fn in_manifest(bundle: &Path, session: &str) -> Value {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(bundle).expect("在")).expect("是包");
    let mut text = String::new();
    zip.by_name("manifest.json")
        .expect("有清单")
        .read_to_string(&mut text)
        .expect("读得出");
    let manifest: Value = serde_json::from_str(&text).expect("是 JSON");
    manifest["sessions"]
        .as_array()
        .expect("有会话")
        .iter()
        .find(|item| item["id"] == json!(session))
        .cloned()
        .unwrap_or_else(|| panic!("清单里有 {session}：{manifest}"))
}

#[tokio::test]
async fn a_converted_archive_talks_again_and_is_no_longer_marked_anywhere() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source).await;
    let script = Script::new([Play::Says("接上了。")]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;
    import_archive(&mut client, "i1", &bundle).await;
    let before = segment(&target, &session);
    let kept = export(&mut client, &target, &session, "archived.zip").await;
    assert_eq!(in_manifest(&kept, &session)["archived"], json!(true));

    let (_, reply) = unarchive(&mut client, "u1", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    assert!(
        listed(&mut client, "l1", &session)
            .await
            .get("archived")
            .is_none()
    );
    assert_eq!(segment(&target, &session), before, "转本身不写日志");
    let marker = marked(&place(&target, &session)).expect("标记还在");
    assert!(!marker.archive);
    assert_eq!(
        marker.continued_after,
        target.log(&session).last().map(|event| event.seq),
        "记下了转的那一刻日志末尾的序号"
    );

    let said = client.say("after-1", &session, "接着说").await;
    assert!(said.get("error").is_none(), "{said}");
    target.until_turns(&session, 2).await;
    assert!(
        segment(&target, &session).starts_with(&before),
        "接在后面写"
    );
    let asked = script.requests();
    let sent = String::from_utf8(asked[0].1.canonical_bytes()).expect("是 JSON");
    assert!(sent.contains("旧的一句话"), "旧对话在上下文里：{sent}");

    // 重发是空操作，再导同一个包也不变回存档；再导出不再写存档。
    let marker = marked(&place(&target, &session));
    let (_, again) = unarchive(&mut client, "u2", &session).await;
    assert_eq!(again["result"], json!({}), "{again}");
    let reply = import_archive(&mut client, "i2", &bundle).await;
    assert_eq!(reply["result"]["present"], json!([session]), "{reply}");
    assert_eq!(marked(&place(&target, &session)), marker, "一格都没动");
    let out = export(&mut client, &target, &session, "live.zip").await;
    assert!(in_manifest(&out, &session).get("archived").is_none());
}

#[tokio::test]
async fn a_watched_archive_is_reloaded_and_answers_right_away() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source).await;
    let script = Script::new([Play::Says("接上了。"), Play::Says("又接上了。")]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;
    let watching = client
        .call("w1", "subscribe", json!({"stream": "sessions"}))
        .await;
    assert!(watching.get("error").is_none(), "{watching}");
    import_archive(&mut client, "i1", &bundle).await;
    let opened = client.subscribe("o1", &session).await;
    assert!(opened.get("error").is_none(), "{opened}");

    // 转完：看着它的收到 `resync`，会话列表推一条不带 `archived` 的。
    let (mut pushed, reply) = unarchive(&mut client, "u1", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    let resync = json!({"session": session, "stream": "events"});
    let fresh = |push: &Value| {
        push["method"] == "sessions.changed"
            && push["params"]["session"] == json!(session)
            && push["params"]["entry"].get("archived").is_none()
    };
    while !pushed.iter().any(|push| push["method"] == "resync") || !pushed.iter().any(fresh) {
        pushed.push(client.next().await.expect("没断开"));
    }
    let told = pushed
        .iter()
        .find(|push| push["method"] == "resync")
        .expect("上面等到了");
    assert_eq!(told["params"], resync);

    // 不重新订阅也说得了；重新订阅了看得到新的一轮。
    let said = client.say("after-1", &session, "马上接着说").await;
    assert!(said.get("error").is_none(), "{said}");
    target.until_turns(&session, 2).await;
    let opened = client.subscribe("o2", &session).await;
    assert!(opened.get("error").is_none(), "{opened}");
    client.say("after-2", &session, "再说一句").await;
    client.until_turn_ends(&session).await;
}

#[tokio::test]
async fn sessions_that_are_not_archives_are_left_alone_and_unknown_ones_refused() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    client.say("s1", &session, "平常的会话").await;
    home.until_turns(&session, 1).await;
    let opened = client.subscribe("o1", &session).await;
    assert!(opened.get("error").is_none(), "{opened}");
    let (pushed, reply) = unarchive(&mut client, "u1", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    assert!(pushed.is_empty(), "没停它：{pushed:?}");
    assert!(!place(&home, &session).join(MARKER).exists());

    for (id, params, why) in [
        (
            "u2",
            json!({"session": "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a10"}),
            "session_not_found",
        ),
        ("u3", json!({"session": "不是编号"}), "bad_params"),
        ("u4", json!({}), "bad_params"),
    ] {
        let reply = client.call(id, "session.unarchive", params).await;
        assert_eq!(reason(&reply), Some(why), "{reply}");
    }
}

/// 派一个子代理的会话，跑完：交回主会话和子会话。
pub(crate) async fn family(home: &Home) -> (Client, String, String) {
    let router = Router(Arc::new(vec![
        (
            "派一个去查",
            Script::new([
                Play::calls(&[("subagent", &agent("查 A"))]),
                Play::Says("派出去了。"),
                Play::Says("知道了。"),
                Play::Says("知道了。"),
            ]),
        ),
        ("查 A", Script::new([Play::Says("A 查完了。")])),
    ]));
    let mut client = Client::connect(home.core_with_models(Arc::new(router), base_tools()));
    client.hello().await;
    let work = home.work.to_string_lossy().into_owned();
    let session = client.create("c1", &work).await;
    client.say("s1", &session, "派一个去查").await;
    let reported = |home: &Home| {
        let log = home.log(&session);
        let open = log
            .iter()
            .filter(|event| matches!(event.body, Body::TurnStarted(_)))
            .count();
        let ended = log
            .iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count();
        log.iter()
            .any(|event| matches!(event.body, Body::ChildReported(_)))
            && open == ended
    };
    until("子代理报回来、主会话听到了", || reported(home)).await;
    let child = started_child(&home.log(&session)).expect("派了一个");
    (client, session, child.as_str().to_string())
}

#[tokio::test]
async fn the_children_convert_with_it_and_a_half_done_conversion_finishes_when_asked_again() {
    let home = Home::new();
    let (mut client, session, child) = family(&home).await;
    // 两个都改成存档，像导进来的那样。
    let mark = |id: &str| mark(&home, id);
    mark(&session);
    mark(&child);
    let (_, reply) = unarchive(&mut client, "u1", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    assert!(!archived(&place(&home, &session)));
    assert!(!archived(&place(&home, &child)), "子会话一起转");

    // 半路崩了的样子：子会话转好了，它自己还没有。
    mark(&session);
    let done = marked(&place(&home, &child));
    let (_, reply) = unarchive(&mut client, "u2", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    assert!(!archived(&place(&home, &session)));
    assert_eq!(marked(&place(&home, &child)), done, "转好了的不再动");

    // 只转子会话的不碰父会话。
    mark(&session);
    mark(&child);
    let (_, reply) = unarchive(&mut client, "u3", &child).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    assert!(!archived(&place(&home, &child)));
    assert!(archived(&place(&home, &session)));
}

#[tokio::test]
async fn an_archive_of_a_chat_platform_session_is_refused_and_stays_an_archive() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source).await;
    let mut client = Client::connect(target.core(&Script::new([])));
    client.hello().await;
    import_archive(&mut client, "i1", &bundle).await;
    // 主人本人的私聊：没关在沙盒里，人的头碰得到，挡它的只有场所这一条。
    let path = place(&target, &session).join("000000000001.jsonl");
    let log = std::fs::read_to_string(&path).expect("读得出");
    assert!(log.contains(r#""venue":"local""#), "{log}");
    let elsewhere = log.replacen(r#""venue":"local""#, r#""venue":"qq:private:10001""#, 1);
    std::fs::write(&path, elsewhere).expect("写得进");
    let (_, reply) = unarchive(&mut client, "u1", &session).await;
    assert_eq!(reason(&reply), Some("archived"), "{reply}");
    let marker = marked(&place(&target, &session)).expect("标记还在");
    assert!(marker.archive, "照旧是存档");
    assert_eq!(marker.continued_after, None);
}
