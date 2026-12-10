//! Responses 接口 assistant 消息的 `phase`（施工 ME-2，`internal/blueprint/drivers/openai-responses.md`「解码」表里 `message` 那一行、
//! 「编码」第 4 条）：解码时照原样存进正文块的私有数据，编码时带着它的写成完整的 `message` 项；不带的逐字节照旧；同一条回复里落在
//! 工具调用后面的 `commentary` 不写 `phase`。
//!
//! 流的样本 `streams/phase.sse` 是 2026-12-10 经 opencode go 录下的 muse-ember-1.1-free 的真实的流（ME-1），编号、加密的思考换成了
//! 假的，网关的计费明细去掉了。

use std::collections::BTreeMap;
use std::fs;

use crate::support::{family_call, family_dir, gpt, private, responses_sample, text, texts};
use miyu_drivers::Inputs;
use miyu_drivers::openai_responses::{Decoder, encode};
use miyu_kernel::accumulate::{Accumulator, Delta};
use miyu_kernel::block::{Block, Text};
use miyu_kernel::id::Seq;
use miyu_kernel::request::{Message, Request};
use serde_json::{Value, json};

/// 带 `phase` 的一块正文。
fn phased(said: &str, phase: &str) -> Block {
    Block::Text(Text {
        text: said.to_string(),
        private: Some(private(
            "openai-responses",
            &format!(r#"{{"phase":"{phase}"}}"#),
        )),
    })
}

fn call(call_id: &str, provider: &str) -> Block {
    let block = family_call("openai-responses", call_id, "read", "{}", None);
    let Block::ToolCall(mut call) = block else {
        unreachable!("造的是工具调用")
    };
    call.private = Some(private(
        "openai-responses",
        &format!(r#"{{"call_id":"{provider}"}}"#),
    ));
    Block::ToolCall(call)
}

fn request(reply: Vec<Block>) -> Request {
    Request {
        tools: vec![crate::support::read_tool()],
        system: "You are Miyu.".to_string(),
        messages: vec![
            Message::User {
                blocks: vec![text("看看")],
            },
            Message::Assistant { blocks: reply },
            Message::User {
                blocks: vec![text("接着")],
            },
        ],
        stable: 0,
        continuation: false,
        described: Default::default(),
        output_cap: None,
        used: None,
        tail: None,
    }
}

fn body(reply: Vec<Block>) -> Vec<u8> {
    encode(
        &request(reply),
        &gpt(Inputs::default(), None),
        &texts(),
        &BTreeMap::new(),
    )
    .expect("不要 blob 的请求编码得了")
    .body
}

/// 两条 user 中间的那几项。
fn replayed(reply: Vec<Block>) -> Value {
    let value: Value = serde_json::from_slice(&body(reply)).expect("JSON");
    let items = value["input"].as_array().expect("是数组");
    Value::Array(items[1..items.len() - 1].to_vec())
}

fn decoded(bytes: &[u8]) -> Vec<Delta> {
    let mut decoder = Decoder::new();
    let mut deltas = decoder.feed(bytes);
    deltas.extend(decoder.finish().deltas);
    deltas
}

fn assembled(bytes: &[u8]) -> Vec<Block> {
    let mut accumulator = Accumulator::default();
    for delta in decoded(bytes) {
        accumulator.apply(delta).expect("累积器收得下");
    }
    accumulator.finish(Seq::FIRST)
}

fn sample() -> Vec<u8> {
    let path = family_dir("openai-responses").join("streams/phase.sse");
    fs::read(&path).unwrap_or_else(|e| panic!("读不了 {}：{e}", path.display()))
}

/// 真实的流：`message` 项带 `phase`，这一块正文交私有数据 `{"phase":"commentary"}`，拼出来带着它。
#[test]
fn a_message_with_a_phase_gives_its_text_private_data() {
    let deltas = decoded(&sample());
    assert!(
        deltas.iter().any(|delta| matches!(delta, Delta::Private { index: 1, private }
            if private.driver.as_str() == "openai-responses" && private.data.get() == r#"{"phase":"commentary"}"#)),
        "{deltas:#?}"
    );
    let blocks = assembled(&sample());
    assert_eq!(
        blocks[1],
        phased("查看当前目录并读取 README.md", "commentary")
    );
}

/// 只在 `output_item.done` 给 `phase` 的也收；值照原样，不只认 `commentary`；不带的、空的没有私有数据。
#[test]
fn the_phase_is_kept_as_written_wherever_it_comes() {
    let events = [
        r#"{"type":"response.output_item.added","output_index":0,"item":{"id":"msg_1","type":"message","role":"assistant","content":[]}}"#,
        r#"{"type":"response.output_text.delta","output_index":0,"delta":"答完了。"}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"id":"msg_1","type":"message","role":"assistant","phase":"final_answer","content":[{"type":"output_text","text":"答完了。"}]}}"#,
        r#"{"type":"response.output_item.added","output_index":1,"item":{"id":"msg_2","type":"message","role":"assistant","phase":"","content":[]}}"#,
        r#"{"type":"response.output_text.delta","output_index":1,"delta":"没写。"}"#,
        r#"{"type":"response.output_item.done","output_index":1,"item":{"id":"msg_2","type":"message","role":"assistant","phase":"","content":[{"type":"output_text","text":"没写。"}]}}"#,
        r#"{"type":"response.output_item.added","output_index":2,"item":{"id":"msg_3","type":"message","role":"assistant","phase":"later_phase","content":[]}}"#,
        r#"{"type":"response.output_item.done","output_index":2,"item":{"id":"msg_3","type":"message","role":"assistant","phase":"later_phase","content":[{"type":"output_text","text":"整段的。"}]}}"#,
        r#"{"type":"response.completed","response":{"usage":{"input_tokens":10,"output_tokens":3}}}"#,
    ];
    let bytes: String = events
        .iter()
        .map(|data| format!("data: {data}\n\n"))
        .collect();
    assert_eq!(
        assembled(bytes.as_bytes()),
        vec![
            phased("答完了。", "final_answer"),
            text("没写。"),
            phased("整段的。", "later_phase"),
        ]
    );
}

/// 带 `phase` 的正文写成完整的 `message` 项；连着的同一种接成一项，不同的不接；不带的照旧写短的那种。
#[test]
fn a_phased_text_goes_back_as_a_whole_message_item() {
    let reply = vec![
        phased("我先看", "commentary"),
        phased("一下目录。", "commentary"),
        text("顺便说一句。"),
        call("call_2_1", "call_a"),
    ];
    assert_eq!(
        replayed(reply.clone()),
        json!([
            {"type": "message", "role": "assistant", "phase": "commentary", "content": [{"type": "output_text", "text": "我先看一下目录。"}]},
            {"role": "assistant", "content": "顺便说一句。"},
            {"type": "function_call", "call_id": "call_a", "name": "read", "arguments": "{}"}
        ])
    );
    responses_sample("phase", &body(reply));
}

/// 同一条回复里落在工具调用后面的 `commentary` 不写 `phase`，字留在原处（opencode PR #65774：Muse 收到会 400）；别的值照写，
/// 前面没有调用的照写。
#[test]
fn commentary_after_a_call_in_the_same_reply_loses_its_phase() {
    let reply = vec![
        phased("先读 a。", "commentary"),
        call("call_2_1", "call_a"),
        phased("再读 b。", "commentary"),
        call("call_2_2", "call_b"),
        phased("都读完了。", "final_answer"),
    ];
    assert_eq!(
        replayed(reply),
        json!([
            {"type": "message", "role": "assistant", "phase": "commentary", "content": [{"type": "output_text", "text": "先读 a。"}]},
            {"type": "function_call", "call_id": "call_a", "name": "read", "arguments": "{}"},
            {"role": "assistant", "content": "再读 b。"},
            {"type": "function_call", "call_id": "call_b", "name": "read", "arguments": "{}"},
            {"type": "message", "role": "assistant", "phase": "final_answer", "content": [{"type": "output_text", "text": "都读完了。"}]}
        ])
    );
}

/// 老日志（正文没有私有数据）编出来的字节和以前一样：照日志里的 JSON 读回来的块，和造出来的不带私有数据的块编出同样的字节，
/// 都是短的那种；别家的 `phase` 不认。
#[test]
fn an_old_log_without_private_data_replays_byte_for_byte() {
    let from_log: Block =
        serde_json::from_str(r#"{"type":"text","text":"我看一下。"}"#).expect("读得进");
    assert_eq!(
        serde_json::to_string(&from_log).expect("写得出"),
        r#"{"type":"text","text":"我看一下。"}"#
    );
    let foreign = Block::Text(Text {
        text: "我看一下。".to_string(),
        private: Some(private("openai-chat", r#"{"phase":"commentary"}"#)),
    });
    let old = body(vec![from_log, call("call_2_1", "call_a")]);
    assert_eq!(
        old,
        body(vec![text("我看一下。"), call("call_2_1", "call_a")])
    );
    assert_eq!(old, body(vec![foreign, call("call_2_1", "call_a")]));
    let wire = String::from_utf8(old).expect("UTF-8");
    assert!(
        wire.contains(r#"{"role":"assistant","content":"我看一下。"},{"type":"function_call""#),
        "{wire}"
    );
}
