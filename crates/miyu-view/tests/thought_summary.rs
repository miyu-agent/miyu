//! 思考标出是不是模型给的摘要（施工 THS-1，`internal/blueprint/view.md`「种类」的 `thought`）：三家的流照真驱动解出增量，交给
//! 内核的替身跑一轮。供应商明说是摘要的，条目一出现就带 `summary: true`；原样的思考里有加粗的一行也不带；流式的、照日志重建
//! 的两条路一样。

use std::fs;
use std::path::Path;

use miyu_drivers::{Decode, anthropic, openai_chat, openai_responses};
use miyu_kernel::testkit::{Line, Play, Stage};
use miyu_view::Change;
use serde_json::{Value, json};

use crate::support::{json as written, live, of_kind, same, stage};

/// 驱动的流样本 `file`（`internal/designs/samples/drivers/` 下的位置）。
fn sample(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../internal/designs/samples/drivers")
        .join(file);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("读不了 {}：{e}", path.display()))
}

/// 用 `decoder` 解一整段流，照它回第一次请求；调了工具的第二次说「好。」。
fn run(mut decoder: Box<dyn Decode>, sse: &str) -> Stage {
    let mut deltas = decoder.feed(sse.as_bytes());
    let ending = decoder.finish();
    assert!(ending.error.is_none(), "流照常说完：{:?}", ending.error);
    deltas.extend(ending.deltas);
    let mut stage = stage();
    stage.model([Line::streams(deltas), Line::says("好。")]);
    stage.tools([Play::done("lib.rs")]);
    stage.say("看看 src 目录");
    stage
}

/// 跑完的每一步思考的 `text`、`summary`，照先后；顺带查流式的和照日志重建的一样（[`same`]）。
fn thoughts(stage: &Stage) -> Vec<(Value, Option<Value>)> {
    of_kind(&same(stage), "thought")
        .into_iter()
        .map(|entry| {
            let entry = written(entry);
            (entry["text"].clone(), entry.get("summary").cloned())
        })
        .collect()
}

#[test]
fn a_streamed_summary_is_marked_from_the_moment_the_entry_appears() {
    let stage = run(
        Box::new(openai_responses::Decoder::new()),
        &sample("openai-responses/streams/reasoning-summary.sse"),
    );
    assert_eq!(
        thoughts(&stage),
        [(
            json!("**看目录**\n\n用户想看目录。\n\n**先读 src**"),
            Some(json!(true))
        )]
    );
    // 视图流里：头一次出现就带着，之后每一次换成的样子也都带着。
    let (_, changes) = live(&stage);
    let seen: Vec<Value> = changes
        .iter()
        .filter_map(|change| match change {
            Change::Add { entry, .. } | Change::Update { entry, .. } => Some(written(entry)),
            _ => None,
        })
        .filter(|entry| entry["kind"] == "thought")
        .map(|entry| entry["summary"].clone())
        .collect();
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|mark| *mark == json!(true)), "{seen:?}");
}

#[test]
fn a_summary_given_whole_at_the_end_is_marked_too() {
    let stage = run(
        Box::new(openai_responses::Decoder::new()),
        &sample("openai-responses/streams/done-only.sse"),
    );
    assert_eq!(
        thoughts(&stage),
        [(json!("一段\n\n两段"), Some(json!(true)))]
    );
}

#[test]
fn raw_thinking_is_never_marked_even_with_a_bold_line_in_it() {
    // 原样的思考里也有单独一行的加粗：不照字的样子猜，条目里没有 `summary` 这一格。
    let bold = json!("**先看目录**\n\n用户想看目录。");
    let responses = run(
        Box::new(openai_responses::Decoder::new()),
        &sample("openai-responses/streams/reasoning-text.sse"),
    );
    assert_eq!(thoughts(&responses), [(bold.clone(), None)]);
    let chat = run(
        Box::new(openai_chat::Decoder::new()),
        r#"data: {"choices":[{"index":0,"delta":{"role":"assistant","reasoning_content":"**先看目录**\n\n用户"},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"reasoning_content":"想看目录。"},"finish_reason":null}]}

data: {"choices":[{"index":0,"delta":{"content":"好。"},"finish_reason":"stop"}]}

data: [DONE]

"#,
    );
    assert_eq!(thoughts(&chat), [(bold, None)]);
    let anthropic = run(
        Box::new(anthropic::Decoder::new()),
        &sample("anthropic/streams/thinking-signature.sse"),
    );
    assert_eq!(thoughts(&anthropic), [(json!("用户想看目录。"), None)]);
}

#[test]
fn thinking_with_no_words_opens_no_entry() {
    let stage = run(
        Box::new(openai_responses::Decoder::new()),
        &sample("openai-responses/streams/reasoning-encrypted-only.sse"),
    );
    assert_eq!(thoughts(&stage), [], "只有加密内容的思考不开条目");
}
