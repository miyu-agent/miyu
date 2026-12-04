//! 不打断，退回一条排着的（施工 Q-W，`session.withdraw`）：真的核心，回合停在请求上，排两句，先退最新的、再点名退另一句；
//! 这一轮一直在跑，都退完了打断「接着发」也不再开一轮。不在队里的 `already_heard`，没有排着的 `nothing_queued`。在等头一次回答
//! 时说的一句被重发的请求带上、还一个字都没回，也退得回（施工 WD-10）：回执同样只附那条退回，重发的请求和这句话从没说过时
//! 逐字节一样；回了字的拒 `already_heard`。

use serde_json::{Value, json};

use crate::support::{Client, Home, reason, until};
use miyu_kernel::event::{Body, CallResult};
use miyu_session::testkit::{Play, Script};

/// 说一句，交回那条 `message.user` 的序号。
async fn queued(client: &mut Client, id: &str, session: &str, text: &str) -> u64 {
    let reply = client.say(id, session, text).await;
    reply["result"]["events"][0].as_u64().expect("记下了那句话")
}

async fn withdraw(client: &mut Client, id: &str, params: Value) -> Value {
    client.call(id, "session.withdraw", params).await
}

#[tokio::test]
async fn queued_messages_are_taken_back_one_at_a_time() {
    let home = Home::new();
    let script = Script::new([Play::Holds, Play::Says("二。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    let first = queued(&mut client, "c2", &session, "one").await;
    until("请求停住", || script.requests().len() == 1).await;
    let two = queued(&mut client, "c3", &session, "two").await;
    let three = queued(&mut client, "c4", &session, "three").await;

    let reply = withdraw(&mut client, "c5", json!({"session": session})).await;
    assert!(reply["result"]["events"].is_array(), "{reply}");
    let reply = withdraw(
        &mut client,
        "c6",
        json!({"session": session, "message": two}),
    )
    .await;
    assert!(reply["result"]["events"].is_array(), "{reply}");
    let withdrawn: Vec<Vec<u64>> = home
        .log(&session)
        .iter()
        .filter_map(|event| match &event.body {
            Body::MessageWithdrawn(withdrawn) => {
                Some(withdrawn.messages.iter().map(|seq| seq.get()).collect())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        withdrawn,
        vec![vec![three], vec![two]],
        "先退最新的，再退点名的"
    );
    assert!(
        !home
            .log(&session)
            .iter()
            .any(|event| matches!(event.body, Body::TurnEnded(_))),
        "这一轮还在跑"
    );

    // 开这一轮的那一句、退过的：她听到了，或者已经不在队里。
    for (id, message) in [("c7", first), ("c8", three)] {
        let reply = withdraw(
            &mut client,
            id,
            json!({"session": session, "message": message}),
        )
        .await;
        assert_eq!(reason(&reply), Some("already_heard"), "{reply}");
    }
    let reply = withdraw(&mut client, "c9", json!({"session": session})).await;
    assert_eq!(reason(&reply), Some("nothing_queued"), "{reply}");
    assert_eq!(reply["error"]["message"], json!("没有排队的消息。"));

    // 都退完了：打断时「接着发」也没有能发的，不再开一轮。
    let stop = json!({"session": session, "queued": "send"});
    client.call("c10", "session.interrupt", stop).await;
    home.until_turns(&session, 1).await;
    let started = home
        .log(&session)
        .iter()
        .filter(|event| matches!(event.body, Body::TurnStarted(_)))
        .count();
    assert_eq!(started, 1, "不再开一轮");
    assert_eq!(script.requests().len(), 1);
}

#[tokio::test]
async fn a_word_carried_before_any_reply_is_taken_back_and_the_request_sent_again() {
    let home = Home::new();
    let script = Script::new([Play::Stalls, Play::Stalls, Play::Says("好。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    queued(&mut client, "c2", &session, "one").await;
    until("头一次请求", || script.requests().len() == 1).await;
    // 她一个字都还没回：撤掉重发，带上这一句。
    let two = queued(&mut client, "c3", &session, "two").await;
    until("带上它重发", || script.requests().len() == 2).await;

    let reply = withdraw(
        &mut client,
        "c4",
        json!({"session": session, "message": two}),
    )
    .await;
    let events = reply["result"]["events"].as_array().expect("退回了");
    assert_eq!(events.len(), 1, "{reply}");
    home.until_turns(&session, 1).await;
    let log = home.log(&session);
    let withdrawn = log
        .iter()
        .find(|event| matches!(event.body, Body::MessageWithdrawn(_)))
        .expect("记了退回");
    assert_eq!(Some(withdrawn.seq.get()), events[0].as_u64());
    let superseded = log
        .iter()
        .filter(|event| matches!(&event.body, Body::ModelCalled(called) if called.result == CallResult::Superseded))
        .count();
    assert_eq!(superseded, 2, "撤掉了两次：说那一句时、退回它时");
    // 重发的请求和这句话从没说过时（头一次请求）逐字节一样。
    let requests = script.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests[2].1.canonical_bytes(),
        requests[0].1.canonical_bytes()
    );
    assert_ne!(
        requests[1].1.canonical_bytes(),
        requests[0].1.canonical_bytes()
    );
}

#[tokio::test]
async fn a_carried_word_is_already_heard_once_she_starts_answering() {
    let home = Home::new();
    let script = Script::new([Play::Stalls, Play::Holds]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    client.subscribe("c2", &session).await;
    queued(&mut client, "c3", &session, "one").await;
    until("头一次请求", || script.requests().len() == 1).await;
    let two = queued(&mut client, "c4", &session, "two").await;
    // 带上它重发的那一次回了头一段：推了增量，内核处理过了。
    loop {
        let push = client.next().await.expect("没断开");
        if push["params"]["event"]["kind"] == json!("model.delta") {
            break;
        }
    }
    let reply = withdraw(
        &mut client,
        "c5",
        json!({"session": session, "message": two}),
    )
    .await;
    assert_eq!(reason(&reply), Some("already_heard"), "{reply}");
    assert_eq!(script.requests().len(), 2, "没有撤掉重发");
}
