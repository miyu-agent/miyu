//! 人对只读存档直接说话，核心先把它转成普通会话再照常办（施工 ARC-2，`internal/blueprint/protocol.md`「办之前过的几道」第 5 条）：
//! 真核心走一遍，全程不调 `session.unarchive`。开着看的头先收到 `resync`，重新订阅以后新的一轮一条不少、不重；没人开着的也说得了；
//! 同一个连接连着发的两句都成、先后不变；几个连接同时说只转一次、句句都进去；子会话一起转，只对子会话说的不碰父会话；记忆照旧
//! 只从转的那一刻以后抽取。照旧拒的在 `session_archive_refused.rs`。

use std::sync::Arc;

use serde_json::{Value, json};

use miyu_kernel::event::{Body, EndReason};
use miyu_session::testkit::{Once, Play, Script};
use miyu_store::bundle::{archived, marked};

use crate::session_import::exported_with_memory;
use crate::session_unarchive::{exported, family, import_archive, listed, mark, place, segment};
use crate::support::*;

/// `session.send` 的一行。
fn send(id: &str, session: &str, text: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "session.send", "params": {"session": session, "text": text}})
        .to_string()
}

/// 日志里人说的几句，照先后。
fn spoken(home: &Home, session: &str) -> Vec<String> {
    home.log(session)
        .iter()
        .filter_map(|event| match &event.body {
            Body::MessageUser(message) => Some(message.text()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn the_ones_watching_resync_first_and_miss_nothing() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source).await;
    let core = target.core(&Script::new([Play::Says("接上了。")]));
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    import_archive(&mut client, "i1", &bundle).await;
    let old = target.log(&session).last().expect("有旧对话").seq.get();
    let opened = client.subscribe("o1", &session).await;
    assert!(opened.get("error").is_none(), "{opened}");
    // 另一个头开着同一个存档的视图流。
    let view = json!({"session": session, "stream": "view"});
    let mut viewer = Client::connect(core);
    viewer.hello().await;
    let opened = viewer.call("v1", "subscribe", view.clone()).await;
    assert!(opened.get("error").is_none(), "{opened}");

    client.line(&send("after-1", &session, "接着说")).await;
    let (pushed, reply) = client.until_reply("after-1").await;
    assert!(reply.get("error").is_none(), "{reply}");
    let resync = |stream: &str| json!({"session": session, "stream": stream});
    let told: Vec<&Value> = pushed.iter().collect();
    assert_eq!(told.len(), 1, "回应之前只有一条：{told:?}");
    assert_eq!(told[0]["method"], "resync");
    assert_eq!(told[0]["params"], resync("events"));

    // 照看到的最后一条重新订阅：补的和推的接起来就是日志里新的那一截。
    let (mut seen, reply) = client.subscribe_after("o2", &session, json!(old)).await;
    assert!(reply.get("error").is_none(), "{reply}");
    if !kinds(&seen).contains(&"turn.ended".to_string()) {
        seen.extend(client.until_turn_ends(&session).await);
    }
    let seen: Vec<Value> = events(&seen)
        .into_iter()
        .filter(|event| event.get("seq").is_some())
        .collect();
    let written: Vec<Value> = logged(&target, &session)
        .into_iter()
        .filter(|event| event["seq"].as_u64() > Some(old))
        .take(seen.len())
        .collect();
    assert_eq!(seen, written, "一条不少、不重");
    assert_eq!(seen.last().expect("有")["kind"], "turn.ended");
    assert_eq!(spoken(&target, &session), ["旧的一句话", "接着说"]);

    // 只看着的那个头也收到 `resync`，重新订阅了看得到新的一轮。
    loop {
        let next = viewer.next().await.expect("没断开");
        if next["method"] == "resync" {
            assert_eq!(next["params"], resync("view"));
            break;
        }
    }
    let page = viewer.call("v2", "subscribe", view).await.to_string();
    for text in ["旧的一句话", "接着说", "接上了。"] {
        assert_eq!(page.matches(text).count(), 1, "{text}：{page}");
    }
}

#[tokio::test]
async fn an_archive_nobody_opened_goes_on_when_spoken_to() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source).await;
    let script = Script::new([Play::Says("接上了。")]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;
    import_archive(&mut client, "i1", &bundle).await;
    let before = segment(&target, &session);
    let old = target.log(&session).last().map(|event| event.seq);

    let said = client.say("after-1", &session, "接着说").await;
    assert!(said.get("error").is_none(), "{said}");
    target.until_turns(&session, 2).await;
    let item = listed(&mut client, "l1", &session).await;
    assert!(item.get("archived").is_none(), "{item}");
    let marker = marked(&place(&target, &session)).expect("标记还在");
    assert!(!marker.archive);
    assert_eq!(marker.continued_after, old, "记下了转的那一刻");
    assert!(
        segment(&target, &session).starts_with(&before),
        "接在后面写"
    );
    let asked = script.requests();
    let sent = String::from_utf8(asked[0].1.canonical_bytes()).expect("是 JSON");
    assert!(sent.contains("旧的一句话"), "旧对话在上下文里：{sent}");
}

#[tokio::test]
async fn requests_sent_back_to_back_both_go_through_in_order() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source).await;
    let mut client = Client::connect(target.core(&Script::new([Play::Says("接上了。")])));
    client.hello().await;
    import_archive(&mut client, "i1", &bundle).await;
    let level = json!({"jsonrpc": "2.0", "id": "p1", "method": "session.set_permission_level",
        "params": {"session": session, "read_only": true}});
    client
        .line(&format!("{level}\n{}", send("after-1", &session, "接着说")))
        .await;
    let mut replies = Vec::new();
    while replies.len() < 2 {
        let next = client.next().await.expect("没断开");
        if next.get("id").is_some() {
            assert!(next.get("error").is_none(), "{next}");
            replies.push(next["id"].clone());
        }
    }
    assert_eq!(replies, [json!("p1"), json!("after-1")]);
    target.until_turns(&session, 2).await;
    let kinds: Vec<Value> = logged(&target, &session)
        .into_iter()
        .map(|event| event["kind"].clone())
        .collect();
    let at = |kind: &str| kinds.iter().rposition(|one| one == kind);
    let (level, said) = (at("session.policy_changed"), at("message.user"));
    assert!(level.is_some() && level < said, "先换级别再说：{kinds:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn connections_speaking_at_once_convert_it_once_and_all_get_through() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source).await;
    // 每次都慢半拍：后到的要是又停一次，正好停在回答的半路上。
    let late = |_| Play::Late {
        ms: 300,
        text: "听到了。",
    };
    let core = target.core(&Script::new((0..9).map(late)));
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    import_archive(&mut client, "i1", &bundle).await;
    let opened = client.subscribe("o1", &session).await;
    assert!(opened.get("error").is_none(), "{opened}");
    let old = target.log(&session).last().map(|event| event.seq);

    let start = Arc::new(tokio::sync::Barrier::new(8));
    let speaking: Vec<_> = (0..8)
        .map(|n| {
            let (core, session, start) = (Arc::clone(&core), session.clone(), Arc::clone(&start));
            tokio::spawn(async move {
                let mut client = Client::connect(core);
                client.hello().await;
                start.wait().await;
                let id = format!("at-once-{n}");
                client.say(&id, &session, &format!("第 {n} 句")).await
            })
        })
        .collect();
    for one in speaking {
        let reply = one.await.expect("没崩");
        assert!(reply.get("error").is_none(), "{reply}");
    }
    let mut said = spoken(&target, &session).split_off(1);
    said.sort();
    let wanted: Vec<String> = (0..8).map(|n| format!("第 {n} 句")).collect();
    assert_eq!(said, wanted, "句句都进去，不重");
    let marker = marked(&place(&target, &session)).expect("标记还在");
    assert!(!marker.archive);
    assert_eq!(marker.continued_after, old, "只转了一次");
    // 转好了的不再停它：说的话都答完了，没有哪一轮半路断掉；开着看的只收到一条 `resync`。
    let turns = || -> (usize, Vec<EndReason>) {
        let log = target.log(&session);
        let last = log
            .iter()
            .rposition(|event| matches!(event.body, Body::MessageUser(_)));
        let new = log.iter().filter(|event| Some(event.seq) > old);
        let started = new
            .clone()
            .filter(|event| matches!(event.body, Body::TurnStarted(_)));
        let ended = new.filter_map(|event| match &event.body {
            Body::TurnEnded(ended) => Some(ended.reason.clone()),
            _ => None,
        });
        let after = log[last.unwrap_or(0)..].iter();
        let answered = after.filter(|event| matches!(event.body, Body::TurnEnded(_)));
        match answered.count() {
            0 => (0, Vec::new()),
            _ => (started.count(), ended.collect()),
        }
    };
    until("说的话都答完", || {
        let (started, ended) = turns();
        started > 0 && started == ended.len()
    })
    .await;
    let (_, ended) = turns();
    assert!(
        ended.iter().all(|why| *why == EndReason::Completed),
        "{ended:?}"
    );
    let mut resyncs = 0;
    while let Some(next) = client
        .next_within(std::time::Duration::from_millis(300))
        .await
    {
        resyncs += usize::from(next["method"] == "resync");
    }
    assert_eq!(resyncs, 1);
    core.stop_sessions().await;
}

#[tokio::test]
async fn children_go_along_and_speaking_to_a_child_leaves_its_parent_alone() {
    let home = Home::new();
    let (mut client, session, child) = family(&home).await;
    mark(&home, &session);
    mark(&home, &child);
    let said = client.say("after-1", &session, "派一个去查，接着说").await;
    assert!(said.get("error").is_none(), "{said}");
    assert!(!archived(&place(&home, &session)));
    assert!(!archived(&place(&home, &child)), "子会话一起转");

    mark(&home, &session);
    mark(&home, &child);
    let kept = marked(&place(&home, &session));
    let said = client.say("after-2", &child, "查 A，再细一点").await;
    assert!(said.get("error").is_none(), "{said}");
    assert!(!archived(&place(&home, &child)));
    assert_eq!(marked(&place(&home, &session)), kept, "父会话还是存档");
}

/// `/dream` 先抽这个会话还没抽的，再整理：存档转了以后抽的只有转以后说的。它在后台答，也走了那条路。
#[tokio::test]
async fn memory_is_extracted_only_from_what_is_said_after_it_goes_on() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported_with_memory(&source, "memory.zip").await;
    let script = Script::new([Play::Says("好。")]).once([
        Once::from(json!({"memories": []}).to_string()),
        Once::from(json!({"keywords": []}).to_string()),
    ]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;
    import_archive(&mut client, "i1", &bundle).await;
    let dream = |id: &str| {
        let params = json!({"session": session, "text": "/dream"});
        (id.to_string(), params)
    };
    // 光转、还没说新的：没有可抽的。
    let (id, params) = dream("d1");
    let dreamt = client.call(&id, "command.run", params).await;
    assert!(dreamt.get("error").is_none(), "{dreamt}");
    assert!(!archived(&place(&target, &session)), "后台答的也转");
    let about = |script: &Script, text: &str| {
        let asked = script.asked();
        asked
            .iter()
            .filter(|ask| format!("{:?}", ask.messages).contains(text))
            .count()
    };
    assert_eq!(about(&script, "旧的一句话"), 0, "{:?}", script.asked());

    let said = client.say("after-1", &session, "新的一句话").await;
    assert!(said.get("error").is_none(), "{said}");
    target.until_turns(&session, 2).await;
    let (id, params) = dream("d2");
    let dreamt = client.call(&id, "command.run", params).await;
    assert!(dreamt.get("error").is_none(), "{dreamt}");
    assert_eq!(about(&script, "新的一句话"), 1, "{:?}", script.asked());
    assert_eq!(about(&script, "旧的一句话"), 0, "{:?}", script.asked());
}
