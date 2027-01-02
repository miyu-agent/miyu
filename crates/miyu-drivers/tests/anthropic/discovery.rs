//! 客户端检索的声明、结果与缓存（施工 LL-4）。

use std::sync::Arc;

use miyu_drivers::anthropic::{fragments_memo, unmarked};
use miyu_drivers::{Discovery, Memo};
use miyu_kernel::request::ToolSpec;
use miyu_kernel::tool::{PLUGIN_DESCRIBE, PLUGIN_INVOKE, PLUGIN_SEARCH};

use super::*;

fn named(name: &str) -> ToolSpec {
    ToolSpec {
        name: name.to_string(),
        ..read_tool()
    }
}

fn native() -> miyu_drivers::Call {
    let mut call = claude(Inputs::default(), None);
    call.discovery = Some(Arc::new(Discovery {
        entry: named(PLUGIN_SEARCH),
        tools: vec![named("weather_now"), named("weather_history")],
    }));
    call
}

fn history() -> Request {
    let found = serde_json::to_string(&vec![
        named("weather_now"),
        named("weather_history"),
        named("missing"),
    ])
    .expect("测试数据应当有效");
    let mut request = request(
        false,
        vec![
            user(vec![text("weather")]),
            assistant(vec![
                family_call(
                    "anthropic",
                    "call_1_1",
                    PLUGIN_SEARCH,
                    "{}",
                    Some("toolu_search"),
                ),
                tool_call("call_1_2", "normal", "{}", None),
                tool_call("call_1_3", PLUGIN_SEARCH, "{}", None),
            ]),
            tool("call_1_1", false, vec![text(&found)]),
            tool("call_1_2", false, vec![text(&found)]),
            tool("call_1_3", true, vec![text(&found)]),
        ],
    );
    request.system.clear();
    request.tools = vec![
        named("normal"),
        named(PLUGIN_DESCRIBE),
        named(PLUGIN_INVOKE),
    ];
    request
}

#[test]
fn defers_tools_but_not_the_search_entry_and_references_only_authentic_results() {
    let encoded =
        encode(&history(), &native(), &texts(), &BTreeMap::new()).expect("测试数据应当有效");
    let body: Value = serde_json::from_slice(&encoded.body).expect("测试数据应当有效");
    let tools = body["tools"].as_array().expect("测试数据应当有效");
    let names: Vec<_> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["normal", PLUGIN_SEARCH, "weather_history", "weather_now"]
    );
    assert!(tools[0].get("defer_loading").is_none());
    assert!(tools[1].get("cache_control").is_some());
    for tool in &tools[2..] {
        assert_eq!(tool["defer_loading"], true);
        assert!(tool.get("cache_control").is_none());
    }
    let results = &body["messages"][2]["content"];
    assert_eq!(results[0]["tool_use_id"], "toolu_search");
    assert_eq!(
        results[0]["content"],
        json!([
            {"type": "tool_reference", "tool_name": "weather_now"},
            {"type": "tool_reference", "tool_name": "weather_history"}
        ])
    );
    assert_eq!(results[1]["content"][0]["type"], "text");
    assert_eq!(results[2]["content"][0]["type"], "text");
    assert_eq!(results[2]["is_error"], true);
}

#[test]
fn memo_matches_full_encoding_when_a_previously_found_tool_changes() {
    let request = history();
    let mut call = native();
    let texts = texts();
    let blobs = BTreeMap::new();
    let mut memo = Memo::new();
    let memoized = |call: &miyu_drivers::Call, memo: &mut Memo| {
        fragments_memo(&request, call, &texts, &blobs, memo)
            .unwrap()
            .to_bytes(&blobs)
            .unwrap()
    };
    let before = memoized(&call, &mut memo);
    assert_eq!(before.body, memoized(&call, &mut memo).body);
    assert_eq!(memo.reused(), request.messages.len());

    let discovery = Arc::make_mut(call.discovery.as_mut().unwrap());
    discovery.tools[0].description.push_str(" Updated.");
    discovery.tools.remove(1);
    let after = memoized(&call, &mut memo);
    let full = encode(&request, &call, &texts, &blobs).expect("测试数据应当有效");
    assert_eq!(after.body, full.body);
    let body: Value = serde_json::from_slice(&unmarked(&after).body).expect("测试数据应当有效");
    assert_eq!(body["messages"][2]["content"][0]["content"], json!([]));
}

#[test]
fn appending_search_results_reuses_the_prefix_and_matches_full_encoding() {
    let mut request = history();
    let results = request.messages.split_off(2);
    let call = native();
    let texts = texts();
    let blobs = BTreeMap::new();
    let mut memo = Memo::new();
    let before = fragments_memo(&request, &call, &texts, &blobs, &mut memo)
        .unwrap()
        .to_bytes(&blobs)
        .expect("测试数据应当有效");
    let prefix = request.messages.len();
    request.messages.extend(results);
    let after = fragments_memo(&request, &call, &texts, &blobs, &mut memo)
        .unwrap()
        .to_bytes(&blobs)
        .expect("测试数据应当有效");
    let full = encode(&request, &call, &texts, &blobs).expect("测试数据应当有效");
    assert_eq!(memo.reused(), prefix);
    assert_eq!(after.body, full.body);
    assert_eq!(after.messages, full.messages);
    let before = unmarked(&before);
    let after = unmarked(&after);
    assert!(
        after
            .body
            .starts_with(&before.body[..before.messages.last().unwrap().end])
    );
}
