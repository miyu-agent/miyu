//! 真删回收处里的会话（施工 TRI-2，`internal/blueprint/protocol.md` 的 `trash.purge`、`trash.clear`）：真核心走一遍。删了的用量留在
//! `journal.jsonl` 里，总数不变；留不了底的不删，一组不成不耽误别的组。关着的场所会话人的头四个方法都碰不到，扩展四个都调不了。
//! 看和恢复在 `trash_sessions.rs`。

use serde_json::{Value, json};

use miyu_models::catalog::{Price, Rates};
use miyu_models::price::Tariff;
use miyu_session::testkit::{Play, Script};

use crate::support::deleting::*;
use crate::support::extensions::*;
use crate::support::providers::{data, profiles, scripted};
use crate::support::served::{replies, served_core_with};
use crate::support::venues::BINDINGS;
use crate::support::*;

/// 每百万输入 1、读缓存 0.5、输出 2 美元。
fn usd() -> Tariff {
    let rates = Rates {
        input: Some(1.0),
        output: Some(2.0),
        cache_read: Some(0.5),
        cache_write: None,
    };
    Tariff {
        price: Price::of(rates, "USD"),
        multiplier: 1.0,
        source: "local".to_string(),
    }
}

/// 说 `n` 句的带价格的核心，造 `n` 个会话各说一句。
async fn talked(home: &Home, n: usize) -> (Client, Vec<String>) {
    let script = Script::new((0..n).map(|_| Play::Says("好。"))).priced(usd());
    let mut client = Client::connect(scripted(home, data(profiles(json!({}))), script));
    client.hello().await;
    let mut sessions = Vec::new();
    for one in 0..n {
        let session = client.create(&format!("c{one}"), "~").await;
        client.say(&format!("s{one}"), &session, "记一笔账").await;
        home.until_turns(&session, 1).await;
        sessions.push(session);
    }
    (client, sessions)
}

/// 一共用了多少：请求数、用量、金额。
async fn spent(client: &mut Client) -> Value {
    let reply = client
        .call("u", "usage.query", json!({"group": ["session", "model"]}))
        .await;
    let mut rows = reply["result"]["rows"].clone();
    let rows = rows.as_array_mut().expect("有 rows");
    rows.sort_by_key(ToString::to_string);
    json!(rows)
}

/// `journal.jsonl` 里留的用量的底是哪几个会话的。
fn kept(home: &Home) -> Vec<String> {
    let journal = std::fs::read_to_string(home.root.journal_file()).unwrap_or_default();
    journal
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["kind"] == "usage.purged")
        .map(|line| {
            let session = line["body"]["session"].as_str();
            session.expect("写着哪个会话").to_string()
        })
        .collect()
}

async fn removed(client: &mut Client, session: &str) {
    let (_, reply) = delete(client, "d", session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
}

#[tokio::test]
async fn a_purged_group_is_gone_and_its_usage_stays() {
    let home = Home::new();
    let (mut client, sessions) = talked(&home, 2).await;
    let reply = client
        .call("f", "session.fork", json!({"session": sessions[0]}))
        .await;
    let child = reply["result"]["session"]
        .as_str()
        .expect("分叉了")
        .to_string();
    let before = spent(&mut client).await;
    assert_eq!(before.as_array().map(Vec::len), Some(2), "{before}");
    for session in &sessions {
        removed(&mut client, session).await;
    }
    let purge = json!({"session": sessions[0]});
    let reply = client.call("p1", "trash.purge", purge.clone()).await;
    assert_eq!(reply["result"], json!({"removed": 2}), "连同子孙：{reply}");
    for gone in [&sessions[0], &child] {
        assert!(!trashed(&home, gone).exists(), "{gone}");
    }
    assert!(trashed(&home, &sessions[1]).exists(), "别的组不动");
    assert_eq!(kept(&home), [sessions[0].clone()], "没请求过的不留");
    assert_eq!(spent(&mut client).await, before, "用量总数不变");
    for method in ["trash.purge", "trash.restore"] {
        let reply = client.call("p2", method, purge.clone()).await;
        assert_eq!(reason(&reply), Some("session_not_found"), "{reply}");
    }
}

/// 单独恢复一个支线、再真删它的父会话：支线接着父会话的日志，打不开了。它的日志还在，列得出来、照样能删。
#[tokio::test]
async fn a_branch_whose_parent_is_purged_cannot_be_opened() {
    let home = Home::new();
    let (mut client, sessions) = talked(&home, 1).await;
    let reply = client
        .call("f", "session.fork", json!({"session": sessions[0]}))
        .await;
    let child = reply["result"]["session"]
        .as_str()
        .expect("分叉了")
        .to_string();
    removed(&mut client, &sessions[0]).await;
    let reply = client
        .call("r", "trash.restore", json!({"session": child}))
        .await;
    assert_eq!(reply["result"], json!({"sessions": [child]}), "{reply}");
    let reply = client
        .call("p", "trash.purge", json!({"session": sessions[0]}))
        .await;
    assert_eq!(reply["result"], json!({"removed": 1}), "{reply}");
    let send = json!({"session": child, "text": "还接得上吗"});
    let reply = client.call("s", "session.send", send).await;
    assert_eq!(reason(&reply), Some("session_not_found"), "{reply}");
    assert_eq!(listed(&mut client, "l").await, std::slice::from_ref(&child));
    removed(&mut client, &child).await;
}

#[tokio::test]
async fn clearing_goes_group_by_group_and_keeps_what_it_cannot_account_for() {
    let home = Home::new();
    let (mut client, sessions) = talked(&home, 3).await;
    let before = spent(&mut client).await;
    for session in &sessions {
        removed(&mut client, session).await;
    }
    // 第一个说不清什么时候删的；第二个的日志读不下去（下一段是个目录），算不出用量的底。
    std::fs::write(trashed(&home, &sessions[0]).join("deleted_at"), "").expect("写得进");
    let next = trashed_log(&home, &sessions[1]).len() + 1;
    let blocked = trashed(&home, &sessions[1]).join(format!("{next:012}.jsonl"));
    std::fs::create_dir(&blocked).expect("建得了");

    let one = json!({"session": sessions[1]});
    let reply = client.call("p1", "trash.purge", one.clone()).await;
    assert_eq!(reason(&reply), Some("internal_error"), "{reply}");
    let meant = client.call("x1", "trash.clear", one).await;
    assert_eq!(reason(&meant), Some("bad_params"), "清空不收会话：{meant}");
    let reply = client.call("x2", "trash.clear", json!({})).await;
    assert_eq!(
        reply["result"],
        json!({"removed": 2, "failed": 1}),
        "{reply}"
    );
    let left = in_trash(&mut client, json!({})).await;
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["session"], sessions[1].as_str());
    assert_eq!(spent(&mut client).await, before, "用量总数不变");

    std::fs::remove_dir(&blocked).expect("删得了");
    let reply = client.call("x3", "trash.clear", json!({})).await;
    assert_eq!(
        reply["result"],
        json!({"removed": 1, "failed": 0}),
        "{reply}"
    );
    let reply = client.call("x4", "trash.clear", json!({})).await;
    assert_eq!(
        reply["result"],
        json!({"removed": 0, "failed": 0}),
        "{reply}"
    );
    let mut all = kept(&home);
    all.sort();
    let mut want = sessions;
    want.sort();
    assert_eq!(all, want);
    assert_eq!(spent(&mut client).await, before);
}

/// 桥删了的关着的群会话（对方不是主人）：人的头列不出、恢复不了、真删不了，清空也不动它；桥自己四个方法都是 `local_only`。
#[tokio::test]
async fn a_confined_venue_session_stays_out_of_reach() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "bot");
    let one = r#"{"session":"{session}"}"#;
    let (gone, restore, purge) = (
        format!("ask:session.delete:{one}"),
        format!("ask:trash.restore:{one}"),
        format!("ask:trash.purge:{one}"),
    );
    install_serving(
        &home,
        "bot",
        &program.name(),
        &steps(&[
            &step,
            "hello",
            r#"ask:venue.session:{"venue":"qq:private:10001","kind":"private","peer":"qq:20002"}"#,
            &gone,
            "ask:trash.list:{}",
            &restore,
            &purge,
            "ask:trash.clear:{}",
            "wait",
        ]),
        "always",
        true,
    );
    let core = served_core_with(&home, &Script::new([Play::Says("好。")]), BINDINGS);
    let got = replies(&path, 7).await;
    let session = got[1]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("造得出：{got:?}"))
        .to_string();
    assert_eq!(got[2]["result"], json!({}), "桥删得了：{got:?}");
    for reply in &got[3..7] {
        assert_eq!(reason(reply), Some("local_only"), "{reply}");
    }

    let mut client = Client::connect(core);
    client.hello().await;
    let mine = client.create("c1", "~").await;
    removed(&mut client, &mine).await;
    let seen = in_trash(&mut client, json!({})).await;
    assert_eq!(seen.len(), 1, "只有自己的：{seen:?}");
    assert_eq!(seen[0]["session"], mine.as_str());
    for method in ["trash.restore", "trash.purge"] {
        let reply = client.call("n", method, json!({"session": session})).await;
        assert_eq!(
            reason(&reply),
            Some("session_not_found"),
            "{method}：{reply}"
        );
    }
    let reply = client.call("x", "trash.clear", json!({})).await;
    assert_eq!(
        reply["result"],
        json!({"removed": 1, "failed": 0}),
        "{reply}"
    );
    assert!(trashed(&home, &session).join("deleted_at").exists());
    assert!(!in_place(&home, &session));
}
