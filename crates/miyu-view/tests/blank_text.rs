//! 中转站回包里只有空白的正文（施工 BT-1，`internal/blueprint/kernel/session.md`「收回复」、`view.md`「种类」的 `reply`）：
//! 三家的流照真驱动解出增量，交给内核的替身跑一轮。只有空白的正文块不推给头、不落盘，后面的块编号照旧；两次工具调用
//! 收在同一段里，时间线不被切开。旧会话里已经落了盘的空白正文，翻页时也跳过。

use miyu_drivers::{Decode, anthropic, openai_chat, openai_responses};
use miyu_kernel::accumulate::{Delta, Kind};
use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{Body as EventBody, Event, MessageAssistant, Piece, TransientBody};
use miyu_kernel::testkit::{Line, Play, Stage};
use miyu_view::{Body, Entry, Projector};
use std::sync::Arc;

use crate::support::*;

/// 用 `decoder` 解一整段流：喂进去的增量，加上收尾时收块的。
fn decoded(mut decoder: Box<dyn Decode>, sse: &str) -> Vec<Delta> {
    let mut deltas = decoder.feed(sse.as_bytes());
    let ending = decoder.finish();
    assert!(ending.error.is_none(), "流照常说完：{:?}", ending.error);
    deltas.extend(ending.deltas);
    deltas
}

/// OpenAI 兼容格式：读 a，中间夹一段只有空行的正文，再读 b。
const OPENAI_CHAT: &str = r#"data: {"choices":[{"index":0,"delta":{"role":"assistant","tool_calls":[{"index":0,"id":"call_a","type":"function","function":{"name":"read","arguments":"{\"path\":\"a\"}"}}]},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"content":"\n\n"},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"tool_calls":[{"index":1,"id":"call_b","type":"function","function":{"name":"read","arguments":"{\"path\":\"b\"}"}}]},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{},"finish_reason":"tool_calls"}]}

data: [DONE]

"#;

/// Anthropic 格式：读 a，中间开了一块正文、一个字都没有就收了，再读 b。
const ANTHROPIC: &str = r#"event: message_start
data: {"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","content":[],"usage":{"input_tokens":30,"output_tokens":1}}}

event: content_block_start
data: {"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"toolu_a","name":"read","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"path\":\"a\"}"}}

event: content_block_stop
data: {"type":"content_block_stop","index":0}

event: content_block_start
data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}

event: content_block_stop
data: {"type":"content_block_stop","index":1}

event: content_block_start
data: {"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_b","name":"read","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"path\":\"b\"}"}}

event: content_block_stop
data: {"type":"content_block_stop","index":2}

event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":40}}

event: message_stop
data: {"type":"message_stop"}

"#;

/// Responses 格式：读 a，中间一项空的 `message`，再读 b。
const RESPONSES: &str = r#"event: response.output_item.added
data: {"type":"response.output_item.added","output_index":0,"item":{"id":"fc_a","type":"function_call","arguments":"","call_id":"call_a","name":"read"}}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","output_index":0,"delta":"{\"path\":\"a\"}"}

event: response.output_item.added
data: {"type":"response.output_item.added","output_index":1,"item":{"id":"msg_1","type":"message","status":"in_progress","role":"assistant","content":[]}}

event: response.output_item.done
data: {"type":"response.output_item.done","output_index":1,"item":{"id":"msg_1","type":"message","status":"completed","role":"assistant","content":[]}}

event: response.output_item.added
data: {"type":"response.output_item.added","output_index":2,"item":{"id":"fc_b","type":"function_call","arguments":"","call_id":"call_b","name":"read"}}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","output_index":2,"delta":"{\"path\":\"b\"}"}

event: response.completed
data: {"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":30,"output_tokens":40}}}

"#;

/// 照剧本跑一轮：第一次请求照 `deltas` 回（读 a、空白正文、读 b），两件工具读完，第二次说「Done.」。
fn run(deltas: Vec<Delta>) -> Stage {
    let mut stage = stage();
    stage.model([Line::streams(deltas), Line::says("Done.")]);
    stage.tools([Play::done("A"), Play::done("B")]);
    stage.say("read a and b");
    stage
}

/// 推给头的正文：每块正文推过的字接起来，照块开始的先后。推了 `start` 的正文块都在里面。
fn pushed_texts(stage: &Stage) -> Vec<String> {
    let mut texts: Vec<((u64, usize), String)> = Vec::new();
    for transient in stage.transients() {
        let TransientBody::ModelDelta(delta) = &transient.body else {
            continue;
        };
        let key = (delta.seen.get(), delta.index);
        match &delta.piece {
            Piece::Start(Kind::Text) => texts.push((key, String::new())),
            Piece::Text(text) => {
                if let Some((_, written)) = texts.iter_mut().find(|(k, _)| *k == key) {
                    written.push_str(text);
                }
            }
            _ => {}
        }
    }
    texts.into_iter().map(|(_, text)| text).collect()
}

/// 落了盘的回复，照先后。
fn replies_of(log: &[Event]) -> Vec<&MessageAssistant> {
    log.iter()
        .filter_map(|event| match &event.body {
            EventBody::MessageAssistant(reply) => Some(reply),
            _ => None,
        })
        .collect()
}

/// 条目里的正文，照先后。
fn reply_texts(entries: &[Entry]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(|entry| match &entry.body {
            Body::Reply(reply) => Some(reply.text.as_str()),
            _ => None,
        })
        .collect()
}

/// 条目里每一段有几步，照先后。
fn group_sizes(entries: &[Entry]) -> Vec<usize> {
    entries
        .iter()
        .filter_map(|entry| match &entry.body {
            Body::Group(group) => Some(group.steps.len()),
            _ => None,
        })
        .collect()
}

/// 三家共用的断言：空白正文没推给头、没落盘；后面那块工具调用的编号照流里的（2）；起止只记留下的两块；两次读收在同一段里，
/// 正文只有「Done.」。
fn blank_text_leaves_no_trace(stage: &Stage) {
    assert_eq!(pushed_texts(stage), ["Done."], "空白正文不推给头");
    let replies = replies_of(stage.log());
    assert_eq!(replies.len(), 2, "两次请求各一条回复：{replies:#?}");
    let first = replies[0];
    assert!(
        first
            .blocks
            .iter()
            .all(|block| matches!(block, Block::ToolCall(_))),
        "空白正文不落盘：{:#?}",
        first.blocks
    );
    assert_eq!(first.blocks.len(), 2);
    assert_eq!(first.indexes, [0, 2], "后面那块照流里的编号");
    let calls = stage.model_calls();
    let spans = calls[0].blocks.as_ref().expect("说完了的回复记了起止");
    assert_eq!(spans.len(), 2, "起止只记留下的两块");
    let entries = same(stage);
    assert_eq!(reply_texts(&entries), ["Done."]);
    assert_eq!(group_sizes(&entries), [2], "两次读收在同一段里");
}

#[test]
fn openai_chat_blank_content_between_two_tool_calls_leaves_no_trace() {
    let deltas = decoded(Box::new(openai_chat::Decoder::new()), OPENAI_CHAT);
    assert!(
        deltas.contains(&Delta::Text {
            index: 1,
            text: "\n\n".to_string()
        }),
        "驱动把空行当正文交上来：{deltas:#?}"
    );
    blank_text_leaves_no_trace(&run(deltas));
}

#[test]
fn anthropic_text_block_that_starts_and_stops_with_nothing_leaves_no_trace() {
    let deltas = decoded(Box::new(anthropic::Decoder::new()), ANTHROPIC);
    assert!(
        deltas.contains(&Delta::Start {
            index: 1,
            kind: Kind::Text
        }),
        "驱动照开了一块正文：{deltas:#?}"
    );
    blank_text_leaves_no_trace(&run(deltas));
}

#[test]
fn responses_empty_message_item_leaves_no_trace() {
    let deltas = decoded(Box::new(openai_responses::Decoder::new()), RESPONSES);
    assert!(
        deltas.contains(&Delta::Start {
            index: 1,
            kind: Kind::Text
        }),
        "驱动照开了一块正文：{deltas:#?}"
    );
    blank_text_leaves_no_trace(&run(deltas));
}

/// 旧会话里已经落了盘的空白正文（修以前的内核写的）：翻页不画它，前后两次读收在同一段里。
#[test]
fn a_blank_reply_already_on_disk_does_not_split_the_steps() {
    let mut stage = stage();
    stage.model([
        Line::calls("BLANK", &[("read", r#"{"path":"a"}"#)]),
        Line::calls("BLANK", &[("read", r#"{"path":"b"}"#)]),
        Line::says("Done."),
    ]);
    stage.tools([Play::done("A"), Play::done("B")]);
    stage.say("read a and b");
    // 照修以前的样子改写日志：那两块正文落盘时只有空行。
    let old: Vec<Event> = stage
        .log()
        .iter()
        .cloned()
        .map(|mut event| {
            if let EventBody::MessageAssistant(reply) = &mut event.body {
                for block in &mut reply.blocks {
                    if let Block::Text(Text { text, .. }) = block
                        && text == "BLANK"
                    {
                        *text = "\n\n".to_string();
                    }
                }
            }
            event
        })
        .collect();
    let blanks = replies_of(&old)
        .iter()
        .flat_map(|reply| &reply.blocks)
        .filter(|block| matches!(block, Block::Text(Text { text, .. }) if text == "\n\n"))
        .count();
    assert_eq!(blanks, 2, "日志里确实有两段空白正文");
    let mut projector = Projector::new(Arc::new(texts("en")), None);
    for event in &old {
        projector.event(event);
    }
    let entries = projector.entries();
    assert_eq!(reply_texts(entries), ["Done."], "空白正文不画");
    assert_eq!(group_sizes(entries), [2], "两次读收在同一段里");
}
