//! 说 Anthropic 写法的假服务器（施工 AN-1，`http_thinking.rs`、`thinking_log.rs` 共用）：带签名的思考、思考被拒的 400、起标题的
//! 回答。一轮答完内核会另起标题：剧本给它留一个回答，等它记下了再开下一轮，请求的先后才是定的。

use std::time::Duration;

use super::super::{Home, ask, say, until_turn_ends, watch, within};
use super::{configs, routes};
use miyu_config::secret::Reference;
use miyu_http::testkit::{Piece, Reply, Server};
use miyu_kernel::event::{Body, Purpose};
use miyu_session::{Handle, Pushed, Routes, Subscription};
use serde_json::{Value, json};

/// 官方文档给的原话（2026-12-17 查的）。
pub const BOUND: &str = "messages.1.content.0: Invalid `signature` in `thinking` block. The block is bound to a different conversation. Remove the block, or set `thinking.block_binding.prefix_mismatch_behavior` to \"drop_block\".";

/// 一家 `claude`，驱动 `anthropic`，模型 `m` 的窗口一百万（手动压缩要有限额，又不会自动压）。
pub fn served(home: &mut Home, server: &Server) -> Routes {
    let source = format!(
        "[providers.claude]\ndriver = \"anthropic\"\nbase_url = \"{}\"\nkey = {{ env = \"CLAUDE_KEY\" }}\n\n[providers.claude.models.m]\nwindow = 1000000\n\n[models]\nchat = \"claude/m\"\n",
        server.base_url
    );
    home.configs = configs(
        &source,
        &[(Reference::Env("CLAUDE_KEY".to_string()), "sk-ant-test")],
    );
    routes(json!({}), Duration::from_secs(60))
}

/// 一次回答：一块带签名 `signature` 的思考，接着一段正文 `text`。
pub fn thought(signature: &str, text: &str) -> Reply {
    let events = [
        json!({"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","content":[],"stop_reason":null,"usage":{"input_tokens":40,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"想一想。"}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":signature}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":text}}),
        json!({"type":"content_block_stop","index":1}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":9}}),
        json!({"type":"message_stop"}),
    ];
    stream(&events)
}

/// 起标题的回答：一段正文。
pub fn titled() -> Reply {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../internal/designs/samples/drivers/anthropic/streams/text.sse");
    Reply::stream(vec![Piece::Bytes(
        std::fs::read(&path).expect("样本读得到"),
    )])
}

/// 思考块被当成绑在别的对话上拒了：400。
pub fn bound() -> Reply {
    let body = json!({"type":"error","error":{"type":"invalid_request_error","message":BOUND}});
    Reply::error(400, &[], &body.to_string())
}

/// 等到推来起标题的那一条 `model.called`：之后的请求才轮到这一轮。
pub async fn until_titled(subscription: &mut Subscription) {
    loop {
        let next = within("推送", subscription.next()).await.expect("订阅没断");
        if let Pushed::Events(events) = &*next
            && events.iter().any(|event| {
                matches!(&event.body, Body::ModelCalled(called) if called.purpose == Some(Purpose::Title))
            })
        {
            return;
        }
    }
}

/// 说一句、等这一轮说完。
pub async fn turn(handle: &Handle, id: &str, words: &str) {
    let mut pushes = watch(handle).await;
    ask(handle, id, say(words)).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
}

/// 第一轮：说一句、等这一轮说完，再等起标题的那一次记下。
pub async fn first_turn(handle: &Handle, words: &str) {
    let mut pushes = watch(handle).await;
    ask(handle, "cmd-1", say(words)).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    until_titled(&mut pushes).await;
}

/// 摘要请求的回答：一段正文 `text`。
pub fn summary(text: &str) -> Reply {
    stream(&[
        json!({"type":"message_start","message":{"id":"msg_2","type":"message","role":"assistant","content":[],"stop_reason":null,"usage":{"input_tokens":40,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":text}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":9}}),
        json!({"type":"message_stop"}),
    ])
}

/// 一串事件写成 SSE 的流：事件名照 `type`。
fn stream(events: &[Value]) -> Reply {
    let sse: String = events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap_or_default()
            )
        })
        .collect();
    Reply::stream(vec![Piece::Bytes(sse.into_bytes())])
}
