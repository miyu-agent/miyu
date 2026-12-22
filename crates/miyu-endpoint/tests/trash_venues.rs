//! 删了的场所会话人的头碰不碰得到（施工 TRI-3，`internal/blueprint/protocol.md` 的 `trash.list` 第 5 条）：和活动的会话同一个判法。
//! 关着的，平台声明了主人、沙盒开关最后是关着的，人的头删得掉，删了以后也列得出、恢复得了、真删得了、清空会带上；开关又开回来
//! 以后桥删的、平台没声明主人的、日志读不出来的，照旧一个都碰不到。子会话跟着组长判。没关起来的、本机的在 `trash_purge.rs`、
//! `trash_sessions.rs`。

use std::path::PathBuf;

use serde_json::{Value, json};

use miyu_kernel::event::Body;
use miyu_session::testkit::Script;

use crate::support::deleting::*;
use crate::support::extensions::*;
use crate::support::served::{replies, served_core};
use crate::support::*;

/// 桥开 `room` 那个群会话（找得到的找回），沙盒开关是 `sandbox`。
fn open(room: &str, sandbox: bool) -> String {
    format!(r#"ask:venue.session:{{"venue":"{room}","kind":"group","sandbox":{sandbox}}}"#)
}

/// 桥对最近一次回应里的那个会话调 `method`。
fn on_last(method: &str) -> String {
    format!(r#"ask:{method}:{{"session":"{{session}}"}}"#)
}

/// 桥 `id` 接平台 `id`、声明的主人是 `owner`，握手以后照 `asks` 一步步问；交回握了手的人的头、桥收到的回应（一问一条）。
async fn asked(
    home: &Home,
    (id, program): (&str, &Program),
    owner: Option<&str>,
    asks: &[String],
) -> (Client, Vec<Value>) {
    let (path, step): (PathBuf, String) = record(home, id);
    let mut all = steps(&[&step, "hello"]);
    all.extend(asks.iter().cloned());
    all.push("serve".to_string());
    install_listed_bridge(home, (id, program), id, owner, &all);
    let core = served_core(home, &Script::new([]));
    let got = replies(&path, asks.len() + 1).await;
    for reply in &got {
        assert!(reply.get("error").is_none(), "桥都做得成：{got:?}");
    }
    let mut client = Client::connect(core);
    client.hello().await;
    (client, got[1..].to_vec())
}

/// 回应里的会话编号。
fn session_of(reply: &Value) -> String {
    let session = reply["result"]["session"].as_str();
    session.unwrap_or_else(|| panic!("{reply}")).to_string()
}

/// `session.created` 记的沙盒开关。
fn created_on(home: &Home, session: &str) -> bool {
    let Body::SessionCreated(created) = &trashed_log(home, session)[0].body else {
        panic!("第 1 条是造会话");
    };
    assert!(created.confined, "关着的：{created:?}");
    created.sandbox
}

/// 人的头四个方法都碰不到 `sessions`，它们原样留在回收处里。
async fn out_of_reach(home: &Home, client: &mut Client, sessions: &[&str]) {
    let seen = in_trash(client, json!({})).await;
    assert!(seen.is_empty(), "一个都不列：{seen:?}");
    for session in sessions {
        for method in ["trash.restore", "trash.purge"] {
            let reply = client.call("n", method, json!({"session": session})).await;
            assert_eq!(
                reason(&reply),
                Some("session_not_found"),
                "{method}：{reply}"
            );
        }
    }
    let reply = client.call("x", "trash.clear", json!({})).await;
    assert_eq!(
        reply["result"],
        json!({"removed": 0, "failed": 0}),
        "{reply}"
    );
    for session in sessions {
        assert!(trashed(home, session).join("deleted_at").exists());
        assert!(!in_place(home, session));
    }
}

/// 两个关着的群，一个造的时候就关了开关、派了一个支线，一个后来才关：人的头删了以后四个方法都办得成。
#[tokio::test]
async fn what_the_head_deleted_it_can_list_restore_purge_and_clear() {
    let home = Home::new();
    let program = Program::new();
    let asks = [
        open("live:room1", false),
        on_last("session.fork"),
        open("live:room2", true),
        open("live:room2", false),
    ];
    let (mut client, got) = asked(&home, ("live", &program), Some("live:owner"), &asks).await;
    let (first, child, second) = (
        session_of(&got[0]),
        session_of(&got[1]),
        session_of(&got[2]),
    );
    assert_eq!(session_of(&got[3]), second, "找回同一个，换了开关");
    for session in [&first, &second] {
        let (_, reply) = delete(&mut client, "d", session).await;
        assert_eq!(reply["result"], json!({}), "人的头删得掉：{reply}");
    }
    assert!(!created_on(&home, &first), "造的时候就关了");
    assert!(created_on(&home, &second), "只有第一条看不出后来关了");

    let seen = in_trash(&mut client, json!({})).await;
    let shown: Vec<_> = seen
        .iter()
        .map(|one| (one["session"].as_str().expect("有编号"), &one["children"]))
        .collect();
    assert_eq!(
        shown,
        [(second.as_str(), &json!(0)), (first.as_str(), &json!(1))]
    );
    for one in &seen {
        assert_eq!(one["listed_by"], "live", "{one}");
        assert!(one.get("operable").is_none(), "删了的操作不了：{one}");
    }
    let newest = in_trash(&mut client, json!({"limit": 1})).await;
    assert_eq!(newest.len(), 1, "{newest:?}");
    assert_eq!(newest[0]["session"], second.as_str());

    // 恢复：连同支线挪回去，人的头照样操作得了，再删一次。
    let one = json!({"session": first});
    let reply = client.call("r", "trash.restore", one.clone()).await;
    assert_eq!(
        reply["result"],
        json!({"sessions": [first, child]}),
        "{reply}"
    );
    assert!(in_place(&home, &first) && in_place(&home, &child));
    let renamed = client
        .call(
            "m",
            "session.set_meta",
            json!({"session": first, "title": "直播间"}),
        )
        .await;
    assert!(renamed.get("error").is_none(), "{renamed}");
    let (_, reply) = delete(&mut client, "d2", &first).await;
    assert_eq!(reply["result"], json!({}), "{reply}");

    // 真删一组，再清空。
    let reply = client.call("p", "trash.purge", one).await;
    assert_eq!(reply["result"], json!({"removed": 2}), "{reply}");
    assert!(!trashed(&home, &first).exists() && !trashed(&home, &child).exists());
    let reply = client.call("x", "trash.clear", json!({})).await;
    assert_eq!(
        reply["result"],
        json!({"removed": 1, "failed": 0}),
        "{reply}"
    );
    assert!(!trashed(&home, &second).exists());
}

/// 开关又开回来的、从来没关过的，桥删了以后人的头照旧碰不到。支线记着派它那一刻的开关（关着），跟着父会话判：也碰不到。
#[tokio::test]
async fn a_room_whose_sandbox_is_back_on_stays_out_of_reach() {
    let home = Home::new();
    let program = Program::new();
    let asks = [
        open("live:room1", false),
        on_last("session.fork"),
        open("live:room1", true),
        on_last("session.delete"),
        open("live:room2", true),
        on_last("session.delete"),
    ];
    let (mut client, got) = asked(&home, ("live", &program), Some("live:owner"), &asks).await;
    let (back, child, never) = (
        session_of(&got[0]),
        session_of(&got[1]),
        session_of(&got[4]),
    );
    assert!(!created_on(&home, &back), "第一条写着关了，后来开回来了");
    assert!(!created_on(&home, &child), "支线自己的开关是关着的");
    out_of_reach(&home, &mut client, &[&back, &child, &never]).await;
}

/// 平台没声明主人的，开关关了也碰不到：活动的时候人的头就删不掉。
#[tokio::test]
async fn without_a_declared_owner_the_trash_stays_out_of_reach() {
    let home = Home::new();
    let program = Program::new();
    let asks = [open("rooms:7", false), on_last("session.delete")];
    let (mut client, got) = asked(&home, ("rooms", &program), None, &asks).await;
    let session = session_of(&got[0]);
    assert!(!created_on(&home, &session));
    out_of_reach(&home, &mut client, &[&session]).await;
}

/// 支线自己的开关是开着的（派它的时候还没关），父会话最后关了：跟着父会话判，单独恢复它也行。
#[tokio::test]
async fn a_child_follows_the_leader_of_its_group() {
    let home = Home::new();
    let program = Program::new();
    let asks = [
        open("live:room1", true),
        on_last("session.fork"),
        open("live:room1", false),
    ];
    let (mut client, got) = asked(&home, ("live", &program), Some("live:owner"), &asks).await;
    let (parent, child) = (session_of(&got[0]), session_of(&got[1]));
    let (_, reply) = delete(&mut client, "d", &parent).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    assert!(created_on(&home, &child), "支线自己的开关是开着的");
    let reply = client
        .call("r", "trash.restore", json!({"session": child}))
        .await;
    assert_eq!(reply["result"], json!({"sessions": [child]}), "{reply}");
    assert!(in_place(&home, &child) && !in_place(&home, &parent));
}

/// 日志读不到末尾，不知道开关后来有没有开回来：当开着，碰不到；读得了以后照常。
#[tokio::test]
async fn an_unreadable_log_counts_as_sandboxed() {
    let home = Home::new();
    let program = Program::new();
    let asks = [open("live:room1", false)];
    let (mut client, got) = asked(&home, ("live", &program), Some("live:owner"), &asks).await;
    let session = session_of(&got[0]);
    let (_, reply) = delete(&mut client, "d", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    // 下一段是个目录：前面的读得出，读到这里出错。
    let next = trashed_log(&home, &session).len() + 1;
    let blocked = trashed(&home, &session).join(format!("{next:012}.jsonl"));
    std::fs::create_dir(&blocked).expect("建得了");
    out_of_reach(&home, &mut client, &[&session]).await;

    std::fs::remove_dir(&blocked).expect("删得了");
    let seen = in_trash(&mut client, json!({})).await;
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0]["session"], session.as_str());
}
