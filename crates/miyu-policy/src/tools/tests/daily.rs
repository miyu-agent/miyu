//! 自动目录按一页查询的开销比较两种入口（设计 25 W13）。

use super::*;

const SIMPLE: &str = r#"{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}"#;

fn automatic(n: usize) -> Vec<ToolEntry> {
    (0..n)
        .map(|i| {
            let mut tool = entry(&format!("lookup_{i:03}"), Access::Read, SIMPLE);
            tool.lazy_group = Some(LazyGroup::Automatic {
                group: "lookup".into(),
            });
            tool
        })
        .collect()
}

fn invoke(snapshot: &Snapshot) -> String {
    let policy = snapshot.policy().unwrap();
    policy
        .assembler
        .assemble(&History::default())
        .tools
        .into_iter()
        .find(|spec| spec.name == "plugin_invoke")
        .unwrap()
        .description
}

#[test]
fn daily_search_hints_only_safe_visible_tools_and_freezes_the_result() {
    let mut tools = automatic(70);
    tools[1].access = Access::Write;
    tools[2].parameters = serde_json::from_str(READ_PARAMETERS).unwrap();
    tools[3].lazy_group = None;
    let snapshot = engineer().with_tools(tools.clone());
    assert_eq!(
        snapshot.sent_names(),
        ["lookup_003", "plugin_invoke", "plugin_search"]
    );
    let hint = invoke(&snapshot);
    assert!(hint.contains("\nlookup_000(id)\nlookup_004(id)"));
    assert!(!hint.contains("The lookup"));
    let frozen = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
    assert_eq!(invoke(&frozen), hint);
    assert_eq!(frozen.policy().unwrap().deferred.len(), 69);
    assert!(
        !frozen
            .discovery()
            .unwrap()
            .entry
            .description
            .contains("lookup_")
    );
    tools.reverse();
    assert_eq!(engineer().with_tools(tools).to_bytes(), frozen.to_bytes());
}

#[test]
fn daily_search_skips_oversized_indexes_and_mixed_selection() {
    let mut mixed = automatic(70);
    mixed[0].lazy_group = Some(LazyGroup::Individual {});
    for tools in [automatic(400), mixed] {
        let snapshot = engineer().with_tools(tools);
        assert_eq!(snapshot.sent_names(), ["plugin_invoke", "plugin_search"]);
        assert!(!invoke(&snapshot).contains("lookup_"));
    }
}

#[test]
fn daily_search_saves_a_page_of_long_descriptions_but_keeps_short_ones() {
    let mut tools = automatic(24);
    assert_eq!(sent_names(&tools), ["plugin_describe", "plugin_invoke"]);
    for tool in &mut tools {
        tool.description = "details ".repeat(120);
    }
    let snapshot = engineer().with_tools(tools.clone());
    assert_eq!(snapshot.sent_names(), ["plugin_invoke", "plugin_search"]);
    assert!(invoke(&snapshot).contains("lookup_023(id)"));
    assert_eq!(
        snapshot.policy().unwrap().deferred["lookup_000"].description,
        tools[0].description
    );
    for tool in &mut tools {
        tool.lazy_group = Some(LazyGroup::Group("lookup".into()));
    }
    assert_eq!(sent_names(&tools).len(), tools.len());
}

#[test]
fn daily_search_drops_optional_hints_before_rejecting_the_directory() {
    let mut tools = automatic(70);
    let mut fixed = entry("fixed", Access::Read, READ_PARAMETERS);
    fixed.description = "x".repeat(25_000);
    tools.push(fixed);
    let snapshot = engineer().with_tools(tools);
    assert_eq!(
        snapshot.sent_names(),
        ["fixed", "plugin_invoke", "plugin_search"]
    );
    assert!(!invoke(&snapshot).contains("lookup_"));
}
