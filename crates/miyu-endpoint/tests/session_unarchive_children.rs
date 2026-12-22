//! 导进来的子会话不算派到一半的（施工 ARC-1，`internal/blueprint/agents.md` 第一条第 8 条，`protocol.md`「会话表」第 8 条）：
//! 真核心走一遍。
//!
//! 一个带子会话的包，父会话的日志里有 `subagent` 调用、没有 `job.started`（别处转来的日志可以是这样，落了盘补不了）。存档
//! 转成能接着聊的、照平常的会话导进来的，父会话一载入就在后台认派到一半的空子会话：导进来的子会话照留、打得开；同一趟里，本机
//! 派到一半的空子会话照收。核心重启以后再载入也一样。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use miyu_kernel::event::{Body, Event};
use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};
use miyu_store::log::{SEGMENT_LIMIT, SessionLog};

use crate::support::deleting::{Router, agent, base_tools, in_place, started_child, trashed};
use crate::support::*;

fn id(session: &str) -> SessionId {
    SessionId::parse(session).expect("合写法")
}

fn router() -> Router {
    let calls = Play::calls(&[("subagent", &agent("查 A"))]);
    let done = || Play::Says("知道了。");
    Router(Arc::new(vec![
        ("接着说", Script::new([done(), done(), done()])),
        (
            "派一个去查",
            Script::new([calls, Play::Says("派出去了。"), done(), done()]),
        ),
        ("查 A", Script::new([Play::Holds])),
    ]))
}

async fn connected(home: &Home) -> (Arc<miyu_endpoint::Core>, Client) {
    with(home, router()).await
}

async fn with(home: &Home, router: Router) -> (Arc<miyu_endpoint::Core>, Client) {
    let core = home.core_with_models(Arc::new(router), base_tools());
    let mut client = Client::connect(core.clone());
    client.hello().await;
    (core, client)
}

/// 日志里有几个回合结束了。
fn ended(log: &[Event]) -> usize {
    log.iter()
        .filter(|event| matches!(event.body, Body::TurnEnded(_)))
        .count()
}

/// 派一个子代理，父会话的第一轮完了才打断它（它的回报落在第一轮以后），停下核心，把父会话的日志改成别处转来的样子（第一轮
/// 为止，工具结果里没有 `job.started`），连子会话一起导出：交回父会话、子会话和包的位置。
async fn bundled(home: &Home) -> (String, String, PathBuf) {
    let router = router();
    let (core, mut client) = with(home, router.clone()).await;
    let work = home.work.to_string_lossy().into_owned();
    let session = client.create("c1", &work).await;
    client.say("s1", &session, "派一个去查").await;
    home.until_turns(&session, 1).await;
    let child = started_child(&home.log(&session)).expect("派了一个");
    let child = child.as_str().to_string();
    until("子代理停在请求上", || {
        !router.0[2].1.requests().is_empty()
    })
    .await;
    let reply = client
        .call(
            "b1",
            "session.interrupt",
            json!({"session": child, "queued": "keep"}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    home.until_turns(&child, 1).await;
    core.stop_sessions().await;
    let path = home
        .root
        .session_dir(&id(&session))
        .join("000000000001.jsonl");
    let mut text = String::new();
    for line in std::fs::read_to_string(&path).expect("读得出").lines() {
        let mut event: Value = serde_json::from_str(line).expect("是 JSON");
        if event["kind"] == "tool.result" {
            event["body"]
                .as_object_mut()
                .expect("是对象")
                .remove("effects");
            text.push_str(&event.to_string());
        } else {
            text.push_str(line);
        }
        text.push('\n');
        if event["kind"] == "turn.ended" {
            break;
        }
    }
    std::fs::write(&path, text).expect("写得进");
    let log = home.log(&session);
    assert!(started_child(&log).is_none(), "父会话没记下 job.started");
    assert_eq!(ended(&log), 1);
    let (_core, mut client) = connected(home).await;
    let out = home.work.join("family.zip");
    let reply = client
        .call(
            "e1",
            "session.export",
            json!({"session": session, "format": "bundle", "to": {"path": out}}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    (session, child, out)
}

/// 导进 `client` 那边；`archive` 是真的当存档导，再转成能接着聊的。
async fn imported(client: &mut Client, bundle: &Path, archive: bool, sessions: [&str; 2]) {
    let params = json!({"path": bundle, "archive": archive});
    let reply = client.call("i1", "session.import", params).await;
    let added = reply["result"]["sessions"].as_array().expect("导得进来");
    for session in sessions {
        assert!(added.contains(&json!(session)), "{reply}");
    }
    if archive {
        let params = json!({"session": sessions[0]});
        let reply = client.call("u1", "session.unarchive", params).await;
        assert_eq!(reply["result"], json!({}), "{reply}");
    }
}

/// 在本机放一个 `parent` 派到一半的空子会话 `child`：只有第一条，父会话的日志里没有它。
fn half_dispatched(home: &Home, parent: &str, child: &str) {
    let line = json!({"seq": 1, "at": "2026-12-22T07:00:00.000Z", "kind": "session.created",
        "by": {"kind": "session", "id": parent}, "cause": format!("{parent}/x"), "body": {"venue": "local",
        "policy": "sha256:97f5f58cebf9e368ddcc668976ce5da07ceb80c7be52ac6d4edcf2ac8a639894",
        "permission": {"level": "full", "read_only": false}, "parent": parent, "depth": 1}});
    let event = Event::from_line(&line.to_string()).expect("合写法");
    let dir = home.root.session_dir(&id(child));
    let mut log = SessionLog::create(&dir, SEGMENT_LIMIT).expect("建得了");
    log.append(&[event]).expect("写得进");
}

/// 后台收拾的那一步跑完了，导进来的子会话还在、打得开：本机那个空的 `empty` 同一趟收走，收的一整趟拿着会话表的锁，打开子会话
/// 要拿同一把锁，回来的时候那一趟已经收完。
async fn swept_but_kept(home: &Home, client: &mut Client, call: &str, empty: &str, child: &str) {
    until("本机派到一半的收走了", || !in_place(home, empty)).await;
    assert!(trashed(home, empty).join("deleted_at").exists());
    let reply = client.subscribe(call, child).await;
    assert!(reply.get("error").is_none(), "子会话打得开：{reply}");
    assert!(in_place(home, child), "导进来的子会话还在");
    assert!(!trashed(home, child).exists());
}

const EMPTY: &str = "01ffffff-2180-7a3c-9e41-5b7d2c8f6a11";
const EMPTY_TOO: &str = "01ffffff-2180-7a3c-9e41-5b7d2c8f6a12";

#[tokio::test]
async fn imported_children_stay_when_the_parent_goes_on() {
    let source = Home::new();
    let (session, child, bundle) = bundled(&source).await;
    for archive in [true, false] {
        let home = Home::new();
        let (_core, mut client) = connected(&home).await;
        imported(&mut client, &bundle, archive, [&session, &child]).await;
        half_dispatched(&home, &session, EMPTY);
        let reply = client.say("after-1", &session, "接着说").await;
        assert!(reply.get("error").is_none(), "{reply}");
        home.until_turns(&session, 2).await;
        swept_but_kept(&home, &mut client, "o1", EMPTY, &child).await;
    }
}

#[tokio::test]
async fn imported_children_stay_when_the_parent_loads_after_a_restart() {
    let source = Home::new();
    let (session, child, bundle) = bundled(&source).await;
    let home = Home::new();
    let (core, mut client) = connected(&home).await;
    imported(&mut client, &bundle, true, [&session, &child]).await;
    half_dispatched(&home, &session, EMPTY);
    let reply = client.say("after-1", &session, "接着说").await;
    assert!(reply.get("error").is_none(), "{reply}");
    home.until_turns(&session, 2).await;
    swept_but_kept(&home, &mut client, "o1", EMPTY, &child).await;
    core.stop_sessions().await;

    half_dispatched(&home, &session, EMPTY_TOO);
    let (_core, mut client) = connected(&home).await;
    let reply = client.subscribe("s2", &session).await;
    assert!(reply.get("error").is_none(), "{reply}");
    swept_but_kept(&home, &mut client, "o2", EMPTY_TOO, &child).await;
}
