//! 按需加载（设计 25 W11）只有入口和回放用外面的名字，派出去的是原工具。

use super::executor::*;
use super::*;
use crate::event::ToolStatus;
use crate::request::ToolSpec;

fn ready() -> Session {
    let mut p = policy();
    p.tools.get_mut("write").unwrap().parameters = approval::raw(
        r#"{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}"#,
    );
    for name in ["read", "write"] {
        p.deferred.insert(
            name.into(),
            ToolSpec {
                name: name.into(),
                description: format!("Use {name}"),
                parameters: p.tools[name].parameters.clone(),
            },
        );
    }
    let mut session = session_with(p);
    session.handle(send(1, "hi"));
    session.handle(stored(5));
    session.handle(hooks_done(turn3(), Vec::new()));
    session
}

fn invoke(name: &str, args: &str) -> String {
    serde_json::json!({"name":name,"arguments_json":args}).to_string()
}

#[test]
fn describe_only_returns_one_schema_without_running_anything() {
    let mut session = ready();
    let actions = call_tools(
        &mut session,
        5,
        &[("plugin_describe", r#"{"name":"read"}"#)],
    );
    let (id, status, by, text) = result_of(&appended_events(&actions)[2]);
    assert_eq!((id, status, by), (call(6, 1), ToolStatus::Ok, By::Kernel));
    let spec: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(spec["name"], "read");
    assert_eq!(spec["parameters"]["properties"]["limit"]["type"], "integer");
    assert!(runs(&allowing(&mut session, stored(8))).is_empty());
}

#[test]
fn known_arguments_go_straight_to_the_original_rules() {
    let mut session = ready();
    let args = invoke("read", r#"{"limit":"3"}"#);
    let actions = call_tools(
        &mut session,
        5,
        &[("plugin_invoke", &args), ("plugin_invoke", &args)],
    );
    let events = appended_events(&actions);
    let Body::MessageAssistant(reply) = &events[0].body else {
        panic!()
    };
    let crate::block::Block::ToolCall(first) = &reply.blocks[0] else {
        panic!()
    };
    assert_eq!((&*first.name, &first.args), ("plugin_invoke", &args));
    let actions = allowing(&mut session, stored(7));
    let dispatched = runs(&actions);
    assert_eq!(dispatched.len(), 2);
    for (i, (id, name, args, _)) in dispatched.iter().enumerate() {
        assert_eq!(*id, call(6, i as u32 + 1));
        assert_eq!(name, "read");
        assert_eq!(args, r#"{"limit":3}"#);
    }
}

#[test]
fn cannot_dispatch_outside_the_directory_or_send_a_non_object() {
    let mut session = ready();
    let attempts = [
        ("plugin_describe", r#"{"name":"shell"}"#),
        ("plugin_invoke", &invoke("shell", "{}")),
        ("plugin_invoke", &invoke("unknown", "{}")),
        ("plugin_invoke", &invoke("read", "[]")),
        ("plugin_invoke", &invoke("read", "")),
        ("plugin_invoke", r#"{"name":"read","arguments_json":{}}"#),
        ("plugin_describe", r#"{"name":"read","extra":true}"#),
        ("read", "{}"),
    ];
    let events = appended_events(&call_tools(&mut session, 5, &attempts));
    assert_eq!(events.len(), 2 + attempts.len());
    for event in &events[2..] {
        assert_eq!(result_of(event).1, ToolStatus::Error);
    }
}

#[test]
fn writes_still_respect_read_only() {
    let mut session = ready();
    session.handle(permission::read_only(2, true));
    let actions = call_tools(
        &mut session,
        5,
        &[("plugin_invoke", &invoke("write", r#"{"path":"log"}"#))],
    );
    assert_eq!(
        result_of(&appended_events(&actions)[2]).1,
        ToolStatus::Denied
    );
}

#[test]
fn outer_arguments_must_be_objects_even_when_the_fields_are_in_order() {
    let mut s = ready();
    let events = appended_events(&call_tools(
        &mut s,
        5,
        &[
            ("plugin_describe", r#"["read"]"#),
            ("plugin_invoke", r#"["read","{}"]"#),
        ],
    ));
    assert_eq!(events.len(), 4);
    for event in &events[2..] {
        assert_eq!(result_of(event).1, ToolStatus::Error);
    }
}

#[test]
fn guard_and_after_observe_the_real_operation() {
    let mut s = ready();
    let args = r#"{ "path": "log" }"#;
    let actions = call_tools(&mut s, 5, &[("plugin_invoke", &invoke("write", args))]);
    let events = appended_events(&actions);
    let Body::MessageAssistant(reply) = &events[0].body else {
        panic!()
    };
    let crate::block::Block::ToolCall(first) = &reply.blocks[0] else {
        panic!()
    };
    assert_eq!(s.tool_for_after(first), Some(("write".into(), args.into())));
    let actions = s.handle(stored(7));
    let Some(Action::GuardTool {
        name, args: input, ..
    }) = actions.last()
    else {
        panic!()
    };
    assert_eq!((name.as_str(), input.as_str()), ("write", args));
    let actions = s.handle(guarded(call(6, 1), approval::ask(Access::Write, true)));
    let events = appended_events(&actions);
    assert!(
        matches!(&events[0].body,Body::ApprovalRequested(request) if request.access == Access::Write && request.call_id == call(6,1))
    );
    assert!(runs(&s.handle(stored(8))).is_empty());
}

#[test]
fn missing_required_fields_return_the_schema_before_dispatch() {
    let mut session = ready();
    let actions = call_tools(
        &mut session,
        5,
        &[("plugin_invoke", &invoke("write", "{}"))],
    );
    let events = appended_events(&actions);
    let (_, status, by, text) = result_of(&events[2]);
    assert_eq!((status, by), (ToolStatus::Error, By::Kernel));
    let schema: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(schema["required"][0], "path");
    assert!(guards(&session.handle(stored(8))).is_empty());
}

#[test]
fn skill_search_works_without_any_plugin_and_never_dispatches() {
    use crate::tool::SkillSummary;
    let mut p = policy();
    p.skill_search = (0..8)
        .map(|i| SkillSummary {
            name: if i == 7 {
                "lunar".into()
            } else {
                format!("guide-{i}")
            },
            description: format!("Lunar 星图 {i}"),
            path: format!("private-{i}/SKILL.md"),
        })
        .collect();
    let mut s = session_with(p);
    s.handle(send(1, "hi"));
    s.handle(stored(5));
    s.handle(hooks_done(turn3(), Vec::new()));
    let actions = call_tools(
        &mut s,
        5,
        &[
            ("skill_search", r#"{"query":"LUNAR"}"#),
            ("skill_search", r#"{"query":"星图 6"}"#),
            ("skill_search", r#"{"query":"private"}"#),
            ("skill_search", r#"{"query":" "}"#),
            ("skill_search", r#"["lunar"]"#),
            ("skill_search", r#"{"query":"lunar","other":1}"#),
        ],
    );
    let events = appended_events(&actions);
    let result = |i: usize| result_of(&events[i + 2]);
    let entries = |i| serde_json::from_str::<Vec<SkillSummary>>(&result(i).3).unwrap();
    assert_eq!(entries(0).len(), 5);
    assert_eq!(entries(0)[0].name, "lunar");
    assert_eq!(entries(1)[0].name, "guide-6");
    assert!(entries(2).is_empty());
    for i in 3..6 {
        assert_eq!(result(i).1, ToolStatus::Error);
    }
    assert!(runs(&allowing(&mut s, stored(13))).is_empty());
}

#[test]
fn batch_describe_looks_up_each_schema_once_in_request_order() {
    let mut s = ready();
    let args = r#"{"names":["write","read","write"]}"#;
    let events = appended_events(&call_tools(&mut s, 5, &[("plugin_describe", args)]));
    let (id, status, by, text) = result_of(&events[2]);
    assert_eq!((id, status, by), (call(6, 1), ToolStatus::Ok, By::Kernel));
    let specs: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0]["name"], "write");
    assert_eq!(specs[0]["parameters"]["required"][0], "path");
    assert_eq!(specs[1]["name"], "read");
    assert_eq!(
        specs[1]["parameters"]["properties"]["limit"]["type"],
        "integer"
    );
    assert!(specs.iter().all(|item| item.get("description").is_none()));
    assert!(runs(&allowing(&mut s, stored(8))).is_empty());
}

#[test]
fn batch_describe_rejects_invalid_queries_without_partial_results() {
    for args in [
        r#"{"names":["read","shell"]}"#,
        r#"{"names":["read"],"name":"read"}"#,
        r#"{"names":["read"],"extra":true}"#,
        r#"{"names":["read"],"names":["write"]}"#,
        r#"{"names":"read"}"#,
        r#"{"names":[1]}"#,
        r#"{"names":[]}"#,
        r#"{"names":["read","read","read","read","read","read","read","read","read"]}"#,
    ] {
        let events = appended_events(&call_tools(&mut ready(), 5, &[("plugin_describe", args)]));
        let (_, status, _, text) = result_of(&events[2]);
        assert_eq!(status, ToolStatus::Error, "{args}");
        assert!(!text.contains("properties"), "{args}");
    }
}
