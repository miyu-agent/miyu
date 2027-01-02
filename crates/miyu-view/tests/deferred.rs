//! 按需工具的查询和实际执行要让视图流、翻页画成一样（施工 LL-3）。

use miyu_kernel::request::ToolSpec;
use miyu_kernel::session::Policy;
use miyu_kernel::testkit::{Line, Play};
use miyu_view::{Body, Change, ToolState};

use crate::support::{json, live, of_kind, policy, policy_stage, same};

fn deferred() -> Policy {
    let mut policy = policy();
    for name in ["read", "web_search"] {
        policy.deferred.insert(
            name.into(),
            ToolSpec {
                name: name.into(),
                description: String::new(),
                parameters: policy.tools[name].parameters.clone(),
            },
        );
    }
    policy
}

#[test]
fn deferred_titles_show_query_and_actual_tool_before_the_result() {
    let mut stage = policy_stage(deferred);
    let query = r#"{"name":"read"}"#;
    let invoke = r#"{"name":"read","arguments_json":"{\"file_path\":\"a.txt\"}"}"#;
    stage.model([
        Line::calls("", &[("plugin_describe", query), ("plugin_invoke", invoke)]),
        Line::says("ok"),
    ]);
    stage.tools([Play::done("A")]);
    stage.say("read");
    let entries = same(&stage);
    let tools = of_kind(&entries, "tool");
    assert_eq!(tools.len(), 2);
    let find = json(tools[0]);
    assert_eq!(find["name"], "plugin_describe");
    assert_eq!(find["args"], query);
    assert_eq!(find["title"]["name"], "Look up tool parameters");
    assert_eq!(find["title"]["object"], "read");

    let run = json(tools[1]);
    assert_eq!(run["name"], "plugin_invoke");
    assert_eq!(run["args"], invoke);
    assert_eq!(run["title"]["name"], "Read");
    assert_eq!(run["title"]["object"], "a.txt");
    let (_, changes) = live(&stage);
    for (name, title) in [
        ("plugin_describe", "Look up tool parameters"),
        ("plugin_invoke", "Read"),
    ] {
        assert!(changes.iter().any(|change| {
            matches!(change, Change::Update { entry, .. }
                if matches!(&entry.body, Body::Tool(tool)
                    if tool.name == name && tool.state == ToolState::Running && tool.title.name == title))
        }));
    }
}

#[test]
fn batch_shows_visible_targets_once_in_query_order() {
    let mut stage = policy_stage(deferred);
    stage.model([
        Line::calls(
            "",
            &[
                (
                    "plugin_describe",
                    r#"{"names":["web_search","read","web_search"]}"#,
                ),
                ("plugin_describe", r#"{"names":["read","disabled_name"]}"#),
                (
                    "plugin_invoke",
                    r#"{"name":"disabled_name","arguments_json":"{}"}"#,
                ),
                ("plugin_invoke", r#"{"name":"read","arguments_json":"[]"}"#),
            ],
        ),
        Line::says("ok"),
    ]);
    stage.say("check the tools");
    let entries = same(&stage);
    let tools = of_kind(&entries, "tool");
    assert_eq!(tools.len(), 4);
    let batch = json(tools[0]);
    assert_eq!(batch["state"], "ok");
    assert_eq!(batch["title"]["object"], "web_search, read");
    let partial = json(tools[1]);
    assert_eq!(partial["state"], "error");
    assert_eq!(partial["title"]["name"], "Look up tool parameters");
    assert_eq!(partial["title"]["object"], "read");
    for tool in &tools[2..] {
        let invoke = json(tool);
        assert_eq!(invoke["state"], "error");
        assert_eq!(invoke["title"]["name"], "plugin_invoke");
    }
}

fn ordinary() -> Policy {
    let mut policy = policy();
    for name in ["plugin_describe", "plugin_invoke"] {
        policy
            .tools
            .insert(name.into(), policy.tools["read"].clone());
    }
    policy
}

#[test]
fn ordinary_tools_with_the_same_names_keep_their_own_titles() {
    let mut stage = policy_stage(ordinary);
    stage.model([
        Line::calls(
            "",
            &[
                ("plugin_describe", r#"{"names":["read"]}"#),
                ("plugin_invoke", r#"{"name":"read","arguments_json":"{}"}"#),
            ],
        ),
        Line::says("ok"),
    ]);
    stage.tools([Play::done("A"), Play::done("B")]);
    stage.say("check the tools");
    let entries = same(&stage);
    let tools = of_kind(&entries, "tool");
    assert_eq!(tools.len(), 2);
    for (entry, expected) in tools.iter().zip(["plugin_describe", "plugin_invoke"]) {
        let tool = json(entry);
        assert_eq!(tool["state"], "ok");
        assert_eq!(tool["title"]["name"], expected);
        assert_eq!(tool["title"]["object"], serde_json::Value::Null);
    }
    for event in stage.log() {
        let encoded = serde_json::to_value(event).unwrap();
        assert!(encoded["body"].get("tool_targets").is_none());
    }
}
