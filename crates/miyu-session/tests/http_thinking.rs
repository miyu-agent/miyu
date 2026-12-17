//! 发回去的思考被拒以后去掉它们重发一次（施工 AN-1，`internal/blueprint/drivers/anthropic.md`「出错分类」、
//! `internal/blueprint/kernel/session.md`「思考被拒，去掉重发」）：Claude 5 这一代的思考块签名绑着产生它时的前缀，前缀变了
//! 整个请求 400。认出那一句的，内核记下以后不再回传、当场再发一次；以后每次请求、重新载入以后都不带那些思考块。
//!
//! 假服务器在本机回环上说 Anthropic 的写法（`support/routing/thinking.rs`）。

use crate::support::routing::thinking::{
    bound, first_turn, served, summary, thought, titled, turn,
};
use crate::support::{Home, ask, until_turn_ends, watch};
use miyu_http::testkit::Server;
use miyu_kernel::event::{Body, CallResult, ModelCalled};
use miyu_kernel::session::Command;
use miyu_session::Handle;
use serde_json::{Value, json};

/// 第 `n` 个请求的请求体。
fn sent(server: &Server, n: usize) -> Value {
    serde_json::from_slice(&server.received()[n].body).expect("请求体是 JSON")
}

/// 请求里发回去的每一块思考的签名，照先后。
fn signatures(body: &Value) -> Vec<String> {
    blocks(body)
        .filter(|block| block["type"] == "thinking")
        .filter_map(|block| block["signature"].as_str().map(str::to_string))
        .collect()
}

/// 请求里每条消息的每一块。
fn blocks(body: &Value) -> impl Iterator<Item = &Value> {
    body["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|message| message["content"].as_array().into_iter().flatten())
}

/// 去掉每一块思考以后的请求体。
fn unthought(mut body: Value) -> Value {
    for message in body["messages"].as_array_mut().into_iter().flatten() {
        if let Some(content) = message["content"].as_array_mut() {
            content.retain(|block| {
                block["type"] != "thinking" && block["type"] != "redacted_thinking"
            });
        }
    }
    body
}

/// 日志里主请求、摘要请求的 `model.called`，照先后。
fn called(home: &Home, handle: &Handle) -> Vec<ModelCalled> {
    home.log(handle.id())
        .into_iter()
        .filter_map(|event| match event.body {
            Body::ModelCalled(called) if called.purpose.is_none() => Some(*called),
            _ => None,
        })
        .collect()
}

/// 那一次记下的不再回传的思考（`thinking_dropped`），照日志里的写法。
fn dropped(called: &ModelCalled) -> Value {
    serde_json::to_value(called).expect("写得成 JSON")["thinking_dropped"].clone()
}

#[tokio::test]
async fn a_rejected_thinking_block_is_left_out_once_and_for_good() {
    let mut home = Home::new();
    let server = Server::start(vec![
        thought("S1", "答一"),
        titled(),
        bound(),
        thought("S2", "答二"),
        thought("S3", "答三"),
        thought("S4", "答四"),
    ])
    .await;
    let routes = served(&mut home, &server);
    let handle = home.create(&routes).await;
    first_turn(&handle, "一").await;
    turn(&handle, "cmd-2", "二").await;

    assert_eq!(server.received().len(), 4, "这一轮正好两次请求");
    let (rejected, resent) = (sent(&server, 2), sent(&server, 3));
    assert_eq!(signatures(&rejected), ["S1"]);
    assert_eq!(
        signatures(&resent),
        Vec::<String>::new(),
        "重发的那一次不带思考"
    );
    assert_eq!(unthought(rejected), resent, "别的一个字节不变");
    let calls = called(&home, &handle);
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1].result, CallResult::Error);
    assert_eq!(
        dropped(&calls[1]),
        json!({"driver": "anthropic", "blocks": 1})
    );
    assert_eq!(calls[2].result, CallResult::Ok, "这一轮成了");
    assert_eq!(dropped(&calls[2]), Value::Null);

    // 下一次请求：旧的照旧不带，这一轮新的思考照带，没有多的失败请求。
    turn(&handle, "cmd-3", "三").await;
    assert_eq!(server.received().len(), 5);
    assert_eq!(signatures(&sent(&server, 4)), ["S2"]);

    // 重新载入以后一样。
    crate::support::stop(&handle).await;
    let handle = home.load(handle.id(), &routes).await;
    turn(&handle, "cmd-4", "四").await;
    assert_eq!(server.received().len(), 6);
    assert_eq!(signatures(&sent(&server, 5)), ["S2", "S3"]);
}

#[tokio::test]
async fn a_resend_that_is_rejected_again_ends_the_turn_once() {
    let mut home = Home::new();
    let server = Server::start(vec![thought("S1", "答一"), titled(), bound(), bound()]).await;
    let routes = served(&mut home, &server);
    let handle = home.create(&routes).await;
    first_turn(&handle, "一").await;
    turn(&handle, "cmd-2", "二").await;

    assert_eq!(server.received().len(), 4, "只重发一次，不转圈");
    assert_eq!(signatures(&sent(&server, 3)), Vec::<String>::new());
    let calls = called(&home, &handle);
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[2].result, CallResult::Error);
    assert_eq!(dropped(&calls[2]), Value::Null, "重发的那一次没有能去掉的");
}

#[tokio::test]
async fn a_session_that_is_never_rejected_replays_its_thinking() {
    let mut home = Home::new();
    let server = Server::start(vec![thought("S1", "答一"), titled(), thought("S2", "答二")]).await;
    let routes = served(&mut home, &server);
    let handle = home.create(&routes).await;
    first_turn(&handle, "一").await;
    turn(&handle, "cmd-2", "二").await;

    let second = sent(&server, 2);
    assert_eq!(signatures(&second), ["S1"]);
    let assistant = &second["messages"][1];
    assert_eq!(
        assistant,
        &json!({"role": "assistant", "content": [
            {"type": "thinking", "thinking": "想一想。", "signature": "S1"},
            {"type": "text", "text": "答一"}
        ]}),
        "思考块原样带签名回传"
    );
}

#[tokio::test]
async fn a_rejected_summary_request_is_resent_and_the_tail_recovers_too() {
    let mut home = Home::new();
    let server = Server::start(vec![
        thought("S1", "答一"),
        titled(),
        thought("S2", "答二"),
        bound(),
        summary("<summary>说了两句。</summary>"),
        bound(),
        thought("S3", "答三"),
    ])
    .await;
    let routes = served(&mut home, &server);
    let handle = home.create(&routes).await;
    first_turn(&handle, "一").await;
    // 第二句七万个字：一组就超了尾巴，压得掉它；尾巴只留第二个回答。
    turn(&handle, "cmd-2", &"x".repeat(70_000)).await;
    let mut pushes = watch(&handle).await;
    let compact = Command::Compact { instructions: None };
    ask(&handle, "cmd-3", compact).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;

    assert_eq!(server.received().len(), 5);
    let (rejected, resent) = (sent(&server, 3), sent(&server, 4));
    assert_eq!(
        signatures(&rejected),
        ["S1"],
        "摘要请求带着第一个回答的思考"
    );
    assert_eq!(signatures(&resent), Vec::<String>::new());
    assert_eq!(unthought(rejected), resent);
    let compacted = home
        .log(handle.id())
        .iter()
        .any(|event| matches!(event.body, Body::ContextCompacted(_)));
    assert!(compacted, "压成了");

    // 压完的下一次：尾巴里的思考绑着压缩以前的前缀，被拒一次，去掉重发。
    turn(&handle, "cmd-4", "四").await;
    assert_eq!(server.received().len(), 7);
    assert_eq!(signatures(&sent(&server, 5)), ["S2"]);
    assert_eq!(signatures(&sent(&server, 6)), Vec::<String>::new());
    let calls = called(&home, &handle);
    let last = calls.last().expect("有请求");
    assert_eq!(last.result, CallResult::Ok);
}
