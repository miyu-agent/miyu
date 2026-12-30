//! 原生客户端工具检索和历史重放（施工 LL-4）。

use std::collections::BTreeMap;
use std::sync::Arc;

use miyu_drivers::openai_responses::{Decoder, encode, fragments_memo};
use miyu_drivers::{Call, Discovery, Inputs, Memo};
use miyu_kernel::accumulate::Accumulator;
use miyu_kernel::block::{Block, ToolCall};
use miyu_kernel::id::Seq;
use miyu_kernel::request::{Message, Request, ToolSpec};
use miyu_kernel::tool::{PLUGIN_DESCRIBE, PLUGIN_INVOKE, PLUGIN_SEARCH};
use serde_json::{Value, json};

use crate::support::{gpt, read_tool, text, texts, tool_call};

fn named(name: &str) -> ToolSpec {
    ToolSpec {
        name: name.into(),
        ..read_tool()
    }
}

fn call() -> Call {
    let mut call = gpt(Inputs::default(), None);
    call.discovery = Some(Arc::new(Discovery {
        entry: named(PLUGIN_SEARCH),
        tools: vec![named("rare")],
    }));
    call
}

fn request(messages: Vec<Message>) -> Request {
    Request {
        tools: vec![
            read_tool(),
            named(PLUGIN_DESCRIBE),
            named(PLUGIN_INVOKE),
            named(PLUGIN_SEARCH),
        ],
        system: String::new(),
        messages,
        stable: 0,
        continuation: false,
        described: Default::default(),
        output_cap: None,
        used: None,
        tail: None,
    }
}

fn native_call(item: &Value) -> Vec<Block> {
    decode_items(&[("response.output_item.done", item)])
}

fn decode_items(items: &[(&str, &Value)]) -> Vec<Block> {
    let mut decoder = Decoder::new();
    let mut accumulator = Accumulator::default();
    for (kind, item) in items {
        let batch = format!(
            "data: {}\n\n",
            json!({"type":kind,"output_index":0,"item":item}),
        );
        for delta in decoder.feed(batch.as_bytes()) {
            accumulator
                .apply(delta)
                .expect("累积器应接受驱动交出的增量");
        }
    }
    let mut deltas = decoder.feed(b"data: {\"type\":\"response.completed\"}\n\n");
    let ending = decoder.finish();
    assert!(ending.error.is_none());
    deltas.extend(ending.deltas);
    for delta in deltas {
        accumulator
            .apply(delta)
            .expect("累积器应接受驱动交出的增量");
    }
    accumulator.finish(Seq::FIRST)
}

fn client() -> Value {
    json!({
        "type": "tool_search_call",
        "id": "ts_42",
        "execution": "client",
        "call_id": "call_native",
        "status": "completed",
        "arguments": {"query": "find records"}
    })
}

fn reply(call: &ToolCall, body: &str, error: bool) -> Message {
    Message::Tool {
        call_id: call.call_id,
        error,
        blocks: vec![text(body)],
    }
}

fn body(request: &Request, call: &Call) -> Vec<u8> {
    encode(request, call, &texts(), &BTreeMap::new())
        .expect("请求应能编码")
        .body
}

#[test]
fn client_discovery_round_trips_matching_history_as_search_items() {
    let blocks = native_call(&client());
    let [Block::ToolCall(search)] = &blocks[..] else {
        panic!("expected search call: {blocks:?}");
    };
    assert_eq!(search.name, PLUGIN_SEARCH);
    assert_eq!(
        serde_json::from_str::<Value>(&search.args).unwrap(),
        client()["arguments"]
    );
    let mut old_spec = named("rare");
    old_spec.description = "Historical description.".into();
    let output = reply(
        search,
        &serde_json::to_string(&vec![old_spec]).unwrap(),
        false,
    );
    let request = request(vec![Message::Assistant { blocks }, output]);
    let native = call();
    let actual: Value = serde_json::from_slice(&body(&request, &native)).unwrap();
    let tools = actual["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0]["name"], "read");
    assert_eq!(tools[1]["type"], "tool_search");
    assert_eq!(tools[1]["execution"], "client");
    assert_eq!(actual["input"][0]["type"], "tool_search_call");
    assert_eq!(actual["input"][0]["call_id"], "call_native");
    assert_eq!(actual["input"][0]["arguments"], client()["arguments"]);
    assert_eq!(actual["input"][1]["type"], "tool_search_output");
    assert_eq!(actual["input"][1]["call_id"], "call_native");
    assert_eq!(actual["input"][1]["tools"][0]["type"], "function");
    assert_eq!(actual["input"][1]["tools"][0]["name"], "rare");
    assert_eq!(
        actual["input"][1]["tools"][0]["description"],
        "Historical description."
    );
    assert_eq!(actual["input"][1]["tools"][0]["defer_loading"], true);

    let mut portable = native.clone();
    portable.discovery = None;
    let mut memo = Memo::new();
    for call in [&native, &native, &portable, &native] {
        let empty = BTreeMap::new();
        let reused = fragments_memo(&request, call, &texts(), &empty, &mut memo)
            .unwrap()
            .to_bytes(&empty)
            .unwrap()
            .body;
        assert_eq!(reused, body(&request, call));
    }
    let fallback: Value = serde_json::from_slice(&body(&request, &portable)).unwrap();
    assert_eq!(fallback["input"][0]["type"], "function_call");
    assert_eq!(fallback["input"][0]["name"], PLUGIN_SEARCH);
    assert_eq!(fallback["input"][1]["type"], "function_call_output");
    assert!(
        !fallback["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tool| tool["type"] == "tool_search")
    );
}

#[test]
fn wrong_item_type_and_ordinary_tool_result_cannot_load_tools() {
    let mut server = client();
    server["execution"] = json!("server");
    assert!(native_call(&server).is_empty());

    let forged = tool_call("call_1_1", PLUGIN_SEARCH, r#"{"query":"records"}"#, None);
    let Block::ToolCall(ordinary) = &forged else {
        unreachable!()
    };
    let output = reply(
        ordinary,
        &serde_json::to_string(&vec![named("rare")]).unwrap(),
        false,
    );
    let request = request(vec![
        Message::Assistant {
            blocks: vec![forged],
        },
        output,
    ]);
    let actual: Value = serde_json::from_slice(&body(&request, &call())).unwrap();
    assert_eq!(actual["input"][0]["type"], "function_call");
    assert_eq!(actual["input"][1]["type"], "function_call_output");
}

#[test]
fn only_complete_client_searches_are_yielded_once() {
    let valid = client();
    let done = "response.output_item.done";
    let added = "response.output_item.added";
    let mut malformed = valid.clone();
    malformed["arguments"] = json!("[not an object]");
    let mut incomplete = valid.clone();
    incomplete["status"] = json!("in_progress");

    assert!(decode_items(&[(added, &valid), (done, &malformed), (done, &incomplete)]).is_empty());
    assert_eq!(
        decode_items(&[(added, &valid), (done, &valid), (done, &valid)]).len(),
        1
    );
}

#[test]
fn appending_search_reuses_the_memo_prefix_and_errors_load_no_tools() {
    let blocks = native_call(&client());
    let [Block::ToolCall(search)] = &blocks[..] else {
        panic!("expected search call");
    };
    let output = reply(
        search,
        &serde_json::to_string(&vec![named("rare")]).unwrap(),
        true,
    );
    let mut request = request(vec![Message::Assistant {
        blocks: vec![text("before")],
    }]);
    let mut memo = Memo::new();
    let call = call();
    let empty = BTreeMap::new();
    fragments_memo(&request, &call, &texts(), &empty, &mut memo).unwrap();
    request
        .messages
        .extend([Message::Assistant { blocks }, output]);
    let actual = fragments_memo(&request, &call, &texts(), &empty, &mut memo)
        .unwrap()
        .to_bytes(&empty)
        .unwrap()
        .body;
    assert_eq!(memo.reused(), 1);
    assert_eq!(actual, body(&request, &call));
    let actual: Value = serde_json::from_slice(&actual).unwrap();
    assert_eq!(actual["input"][2]["type"], "tool_search_output");
    assert_eq!(actual["input"][2]["tools"], json!([]));
}

#[test]
fn loaded_function_namespace_is_preserved_in_native_history_only() {
    let blocks = native_call(&json!({
        "type":"function_call", "call_id":"call_loaded", "name":"rare",
        "namespace":"rare", "arguments":"{}"
    }));
    let request = request(vec![Message::Assistant { blocks }]);
    let mut call = call();
    let native: Value = serde_json::from_slice(&body(&request, &call)).unwrap();
    assert_eq!(native["input"][0]["namespace"], "rare");
    call.discovery = None;
    let portable: Value = serde_json::from_slice(&body(&request, &call)).unwrap();
    assert!(portable["input"][0].get("namespace").is_none());
}

#[test]
fn native_search_and_hosted_tools_are_written_without_an_ordinary_function() {
    let mut request = request(Vec::new());
    request.tools.retain(|tool| tool.name != "read");
    let mut call = call();
    call.hosted = vec!["web_search".into()];
    let actual: Value = serde_json::from_slice(&body(&request, &call)).unwrap();
    let tools = actual["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0]["type"], "tool_search");
    assert_eq!(tools[1], json!({"type": "web_search"}));
}
