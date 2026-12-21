//! 哪些思考标成摘要（施工 THS-1，`internal/blueprint/drivers/openai-responses.md`「怎么走：解码」第 6 条）：同一项里两种字都有的照第一
//! 段字算，空的摘要不标，指到正文那一项上的不标；带不带标记，三家发出去的请求一字不差。单独一种的在流的样本里
//! （`openai_responses_streams.rs`）。

use std::collections::BTreeMap;

use crate::support::{
    call, claude, deepseek, gpt, id, private_thought, read_tool, sees_all, text, texts, thought,
    tool_call,
};
use miyu_drivers::openai_chat::Compat;
use miyu_drivers::openai_responses::Decoder;
use miyu_drivers::{anthropic, openai_chat, openai_responses};
use miyu_kernel::accumulate::{Accumulator, Delta, Kind};
use miyu_kernel::block::{Block, Reasoning};
use miyu_kernel::id::Seq;
use miyu_kernel::request::{Message, Request};
use serde_json::{Value, json};

/// 一项 `kind`（编号 `it_1`）从开到完，中间是 `between`，再说完。
fn stream(kind: &str, between: &[Value], done: &Value) -> Vec<u8> {
    let mut events = vec![
        json!({"type": "response.output_item.added", "output_index": 0, "item": {"id": "it_1", "type": kind}}),
    ];
    events.extend(between.iter().cloned());
    events.push(json!({"type": "response.output_item.done", "output_index": 0, "item": done}));
    events.push(json!({"type": "response.completed", "response": {"status": "completed"}}));
    let mut bytes = Vec::new();
    for event in events {
        let name = event["type"].as_str().expect("有名字");
        bytes.extend_from_slice(format!("event: {name}\ndata: {event}\n\n").as_bytes());
    }
    bytes
}

fn summary(part: u64, delta: &str) -> Value {
    json!({"type": "response.reasoning_summary_text.delta", "item_id": "it_1", "output_index": 0, "summary_index": part, "delta": delta})
}

fn raw(delta: &str) -> Value {
    json!({"type": "response.reasoning_text.delta", "item_id": "it_1", "output_index": 0, "content_index": 0, "delta": delta})
}

/// 解出来的增量，和拼好的回复；累积器都收得下。
fn decode(bytes: &[u8]) -> (Vec<Delta>, Vec<Block>) {
    let mut decoder = Decoder::new();
    let mut deltas = decoder.feed(bytes);
    let ending = decoder.finish();
    assert!(ending.error.is_none(), "{:?}", ending.error);
    deltas.extend(ending.deltas);
    let mut accumulator = Accumulator::default();
    for delta in &deltas {
        accumulator.apply(delta.clone()).expect("累积器收得下");
    }
    (deltas, accumulator.finish(Seq::FIRST))
}

fn words(text: &str) -> Delta {
    Delta::Text {
        index: 0,
        text: text.to_string(),
    }
}

fn reasoning(text: &str, summary: bool) -> Block {
    Block::Reasoning(Reasoning {
        text: text.to_string(),
        private: None,
        summary,
    })
}

const START: Delta = Delta::Start {
    index: 0,
    kind: Kind::Reasoning,
};

#[test]
fn an_item_with_both_kinds_follows_its_first_words() {
    let done = json!({"id": "it_1", "type": "reasoning", "summary": []});
    let (deltas, blocks) = decode(&stream(
        "reasoning",
        &[summary(0, "**看**"), raw("原样"), summary(0, "完")],
        &done,
    ));
    assert_eq!(
        deltas,
        [
            START,
            Delta::Summary { index: 0 },
            words("**看**"),
            words("原样"),
            words("完"),
            Delta::End { index: 0 },
        ]
    );
    assert_eq!(blocks, [reasoning("**看**原样完", true)]);

    let (deltas, blocks) = decode(&stream(
        "reasoning",
        &[raw("原样"), summary(0, "**看**")],
        &done,
    ));
    assert_eq!(
        deltas,
        [
            START,
            words("原样"),
            words("**看**"),
            Delta::End { index: 0 },
        ]
    );
    assert_eq!(blocks, [reasoning("原样**看**", false)]);
}

#[test]
fn an_empty_summary_is_not_marked() {
    // 空的增量、空的整段都不算摘要的字：后面来的原样的思考照样不标，一个字都没有的不留。
    let done = json!({"id": "it_1", "type": "reasoning", "summary": [{"type": "summary_text", "text": ""}]});
    let (_, blocks) = decode(&stream("reasoning", &[summary(0, ""), raw("原样")], &done));
    assert_eq!(blocks, [reasoning("原样", false)]);
    let (deltas, blocks) = decode(&stream("reasoning", &[summary(0, "")], &done));
    assert_eq!(deltas, [START, Delta::End { index: 0 }]);
    assert!(blocks.is_empty());
}

#[test]
fn summary_words_put_on_a_message_item_are_not_marked() {
    // 不照协议的中转站：摘要的增量指到正文那一项上。字照旧接在那一块，不标，累积器不报错。
    let done = json!({"id": "it_1", "type": "message", "content": []});
    let (deltas, blocks) = decode(&stream("message", &[summary(0, "好。")], &done));
    assert!(
        !deltas
            .iter()
            .any(|delta| matches!(delta, Delta::Summary { .. })),
        "{deltas:?}"
    );
    assert_eq!(blocks, [text("好。")]);
}

/// 一段历史，思考都标成 `summary`：没有私有数据的、三家各自的，前后有正文和工具调用。
fn talk(summary: bool) -> Request {
    let marked = |block: Block| match block {
        Block::Reasoning(thought) => Block::Reasoning(Reasoning { summary, ..thought }),
        other => other,
    };
    let blocks = vec![
        thought("**先看目录**\n\n用户想看目录。"),
        private_thought(
            "**看目录**",
            "openai-responses",
            r#"{"id":"rs_1","encrypted_content":"gAAAA"}"#,
        ),
        private_thought("想一想。", "anthropic", r#"{"signature":"S"}"#),
        text("我先看一下。"),
        tool_call("call_1_1", "read", r#"{"path":"src"}"#, None),
    ];
    Request {
        tools: vec![read_tool()],
        system: "You are a helpful assistant.".to_string(),
        messages: vec![
            Message::User {
                blocks: vec![text("看看 src 目录")],
            },
            Message::Assistant {
                blocks: blocks.into_iter().map(marked).collect(),
            },
            Message::Tool {
                call_id: id("call_1_1"),
                error: false,
                blocks: vec![text("lib.rs")],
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

#[test]
fn the_mark_never_changes_what_is_sent() {
    // 每家编码出来的，和它回传的那段思考：不在里面的话这条测试就守不住了。openai-chat 出厂的写法不回传思考。
    let bodies = |summary: bool| -> Vec<(&str, Option<&str>, Vec<u8>)> {
        let (request, texts, blobs) = (talk(summary), texts(), BTreeMap::new());
        let chat = |compat: &Compat| {
            openai_chat::encode(&request, &call(sees_all(), None), compat, &texts, &blobs)
                .expect("不要 blob")
                .body
        };
        vec![
            ("openai-chat", None, chat(&Compat::default())),
            (
                "openai-chat（deepseek）",
                Some("先看目录"),
                chat(&deepseek()),
            ),
            (
                "openai-responses",
                Some("**看目录**"),
                openai_responses::encode(&request, &gpt(sees_all(), None), &texts, &blobs)
                    .expect("不要 blob")
                    .body,
            ),
            (
                "anthropic",
                Some("想一想。"),
                anthropic::encode(&request, &claude(sees_all(), None), &texts, &blobs)
                    .expect("不要 blob")
                    .body,
            ),
        ]
    };
    for ((name, thought, plain), (_, _, marked)) in bodies(false).into_iter().zip(bodies(true)) {
        let (plain, marked) = (
            String::from_utf8_lossy(&plain),
            String::from_utf8_lossy(&marked),
        );
        assert_eq!(marked, plain, "{name}");
        assert!(
            plain.contains(thought.unwrap_or_default()),
            "{name}：{plain}"
        );
    }
}
