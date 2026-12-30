//! 只有节约的字节够多才合并（设计 25 W11）。

use super::*;

fn directory(n: usize) -> Vec<ToolEntry> {
    (0..n)
        .map(|i| {
            let mut tool = entry(&format!("lookup_{i}"), Access::Read, READ_PARAMETERS);
            tool.description
                .push_str(&format!("\n{}", "detail ".repeat(80)));
            tool.parameters = RawJson::of(&serde_json::json!({
                "type":"object","properties":{"path":{"type":"string","description":"path ".repeat(140)}}
            })).unwrap();
            tool.lazy_group = Some(LazyGroup::Group("stats".into()));
            tool
        })
        .collect()
}

#[test]
fn small_groups_expensive_directories_and_collisions_stay_whole() {
    let mut tiny = directory(3);
    for tool in &mut tiny {
        tool.description.clear();
        tool.parameters = serde_json::from_str(READ_PARAMETERS).unwrap();
    }
    let mut collision = directory(40);
    collision.push(entry("plugin_invoke", Access::Write, READ_PARAMETERS));
    for tools in [directory(2), tiny, collision] {
        assert_eq!(sent_names(&tools).len(), tools.len());
        assert!(
            engineer()
                .with_tools(tools)
                .policy()
                .unwrap()
                .deferred
                .is_empty()
        );
    }
}

#[test]
fn sorted_directory_is_stable_and_only_replaces_the_model_face() {
    let mut tools = directory(40);
    tools.extend(two());
    let expected = ["edit", "plugin_describe", "plugin_invoke", "read"];
    assert_eq!(sent_names(&tools), expected);
    let snapshot = engineer().with_tools(tools.clone());
    tools.reverse();
    assert_eq!(snapshot.to_bytes(), engineer().with_tools(tools).to_bytes());
    let frozen = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
    let p = frozen.policy().unwrap();
    assert_eq!(p.deferred.len(), 40);
    assert_eq!(p.tools.len(), 42);
    assert_eq!(
        p.deferred["lookup_1"].parameters,
        p.tools["lookup_1"].parameters
    );
    assert!(p.deferred["lookup_1"].description.contains("detail"));
}

#[test]
fn bare_snapshots_forget_the_directory_too() {
    let bare = engineer().with_tools(directory(40)).bare();
    assert!(bare.sent_names().is_empty());
    assert!(
        bare.policy()
            .unwrap()
            .assembler
            .assemble(&History::default())
            .tools
            .is_empty()
    );
    assert!(
        !String::from_utf8(bare.to_bytes())
            .unwrap()
            .contains("lookup_")
    );
}

#[test]
fn a_small_group_stays_direct_next_to_a_large_one() {
    let mut tools = directory(40);
    for tool in &mut tools[..2] {
        tool.lazy_group = Some(LazyGroup::Group("other".into()));
    }
    let snapshot = engineer().with_tools(tools);
    assert_eq!(
        snapshot.sent_names(),
        ["lookup_0", "lookup_1", "plugin_describe", "plugin_invoke"]
    );
    let request = snapshot
        .policy()
        .unwrap()
        .assembler
        .assemble(&History::default());
    assert_eq!(
        names(request.tools.iter().map(|tool| &tool.name)),
        snapshot.sent_names()
    );
    let listing = &request.tools[2].description;
    assert!(listing.contains("detail"));
    assert_eq!(listing.lines().count(), 1 + 38 * 2);
}

/// 检索入口也照名字排。读回快照还能查，整理会话时不留下入口或路径。
#[test]
fn skill_search_survives_replay_and_is_removed_from_bare_snapshots() {
    let mut snapshot = engineer().with_tools(vec![
        entry("read", Access::Read, READ_PARAMETERS),
        entry("write", Access::Write, READ_PARAMETERS),
    ]);
    let items = (0..40)
        .map(|i| miyu_kernel::tool::SkillSummary {
            name: format!("guide-{i}"),
            description: "Instructions for the task.".into(),
            path: format!("guide-{i}/SKILL.md"),
        })
        .collect();
    let index =
        crate::skill::Directory::build(&snapshot.tools, &"guide ".repeat(600), items).unwrap();
    snapshot.skills = Some(index.notice());
    snapshot.skill_search = Some(index);
    let loaded = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
    assert_eq!(loaded, snapshot);
    let policy = loaded.policy().unwrap();
    assert_eq!(policy.skill_search.len(), 40);
    let request = policy.assembler.assemble(&History::default());
    assert_eq!(
        names(request.tools.iter().map(|t| &t.name)),
        loaded.sent_names()
    );
    let bare = loaded.bare();
    assert!(bare.sent_names().is_empty());
    assert!(bare.policy().unwrap().skill_search.is_empty());
    assert!(
        !String::from_utf8(bare.to_bytes())
            .unwrap()
            .contains("guide-")
    );
}

#[test]
fn long_descriptions_do_not_count_as_savings() {
    let mut tools = directory(40);
    for tool in &mut tools {
        tool.parameters = serde_json::from_str(READ_PARAMETERS).unwrap();
    }
    assert_eq!(sent_names(&tools).len(), tools.len());
}

#[test]
fn a_directory_shows_every_line_and_offers_batched_lookup() {
    let mut tools = directory(40);
    let detail = format!("{}\n  次の行\nlast line", "说明".repeat(70));
    tools[0].description.clone_from(&detail);
    let p = engineer().with_tools(tools).policy().unwrap();
    let request = p.assembler.assemble(&History::default());
    let entry = request
        .tools
        .iter()
        .find(|t| t.name == "plugin_describe")
        .unwrap();
    assert!(entry.description.contains(&detail));
    let params: serde_json::Value = serde_json::from_str(entry.parameters.get()).unwrap();
    assert_eq!(params["required"], serde_json::json!(["names"]));
    assert_eq!(params["properties"]["names"]["maxItems"], 8);
}

#[test]
fn individual_choice_survives_small_groups_and_snapshots() {
    for n in [2, 40] {
        let mut tools = directory(n);
        for tool in &mut tools {
            tool.parameters = serde_json::from_str(READ_PARAMETERS).unwrap();
        }
        tools[0].lazy_group = Some(LazyGroup::Individual {});
        let snapshot = engineer().with_tools(tools);
        let frozen = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
        assert_eq!(snapshot, frozen);
        let p = frozen.policy().unwrap();
        assert_eq!(p.deferred.len(), 1);
        assert!(p.deferred.contains_key("lookup_0"));
        assert!(frozen.sent_names().contains(&"lookup_1".to_string()));
    }
}

#[test]
fn a_forced_large_schema_does_not_subsidize_a_costly_group() {
    let mut tools = directory(4);
    tools[0].lazy_group = Some(LazyGroup::Individual {});
    tools[0].parameters = RawJson::of(&serde_json::json!({
        "type":"object","properties":{"path":{"type":"string","description":"path ".repeat(2500)}}
    }))
    .unwrap();
    for tool in &mut tools[1..] {
        tool.parameters = serde_json::from_str(READ_PARAMETERS).unwrap();
    }
    assert_eq!(
        sent_names(&tools),
        [
            "lookup_1",
            "lookup_2",
            "lookup_3",
            "plugin_describe",
            "plugin_invoke"
        ]
    );
}

#[test]
fn large_catalog_search_keeps_the_front_fixed() {
    for count in [64, 100, 300] {
        let snapshot = engineer().with_tools(directory(count));
        assert_eq!(snapshot.sent_names(), ["plugin_invoke", "plugin_search"]);
        let policy = snapshot.policy().unwrap();
        let request = policy.assembler.assemble(&History::default());
        assert_eq!(policy.deferred.len(), count);
        let search = &request.tools[1];
        assert!(!search.description.contains("lookup_"));
        assert!(search.parameters.get().contains("query"));
    }
    let mut collision = directory(100);
    collision.push(entry("plugin_search", Access::Write, READ_PARAMETERS));
    assert_eq!(sent_names(&collision).len(), collision.len());
}

#[test]
fn native_discovery_is_a_subset_of_the_frozen_visible_face() {
    let mut tools = directory(40);
    tools.extend(two());
    let snapshot = engineer().with_tools(tools);
    let loaded = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
    let discovery = loaded.discovery().unwrap();
    assert_eq!(discovery.entry.name, "plugin_search");
    let policy = loaded.policy().unwrap();
    assert_eq!(
        discovery.tools,
        policy.deferred.into_values().collect::<Vec<_>>()
    );
    assert!(loaded.bare().discovery().is_none());
}

#[test]
fn automatic_candidates_share_a_budget_and_replay_the_selected_directory() {
    let mut tools = directory(7);
    for (i, tool) in tools.iter_mut().enumerate() {
        tool.lazy_group = Some(LazyGroup::Automatic {
            group: format!("package-{i}"),
        });
    }
    // 其余工具也占声明空间。两次省下的字节不够多查一次，三次才够。
    let mut direct = entry("direct", Access::Read, READ_PARAMETERS);
    direct.description = "x".repeat(7000);
    tools.push(direct);
    let mut manual = tools.clone();
    for tool in &mut manual[..7] {
        tool.lazy_group = Some(LazyGroup::Group("manual".into()));
    }
    assert!(engineer().with_tools(manual).lazy.is_none());
    let snapshot = engineer().with_tools(tools.clone());
    let frozen = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
    assert_eq!(frozen.policy().unwrap().deferred.len(), 7);
    assert_eq!(
        frozen.sent_names(),
        ["direct", "plugin_describe", "plugin_invoke"]
    );
    tools.reverse();
    assert_eq!(frozen.to_bytes(), engineer().with_tools(tools).to_bytes());
}

#[test]
fn automatic_candidates_cannot_spend_the_savings_from_manual_groups() {
    let mut tools = directory(40);
    for tool in &mut tools[..3] {
        tool.lazy_group = Some(LazyGroup::Automatic {
            group: "stats".into(),
        });
        tool.parameters = serde_json::from_str(READ_PARAMETERS).unwrap();
    }
    let snapshot = engineer().with_tools(tools);
    assert_eq!(snapshot.policy().unwrap().deferred.len(), 37);
    assert_eq!(
        snapshot.sent_names(),
        [
            "lookup_0",
            "lookup_1",
            "lookup_2",
            "plugin_describe",
            "plugin_invoke"
        ]
    );
}

#[test]
fn small_directory_shows_the_only_required_string_argument() {
    let supported = r#"{"type":"object","properties":{"id":{"type":"string","description":"Parcel ID."}},"required":["id"],"additionalProperties":false}"#;
    let others = [
        r#"{"type":"object","properties":{"id":{"type":"string"}}}"#,
        r#"{"type":"object","properties":{"id":{"type":"string"},"mode":{"type":"string"}},"required":["id"]}"#,
        r#"{"type":"object","properties":{"id":{"type":"string","enum":["one"]}},"required":["id"]}"#,
        r#"{"type":"object","properties":{"bad)":{"type":"string"}},"required":["bad)"]}"#,
        r#"{"type":"object","properties":{"very_very_very_very_long_parameter":{"type":"string"}},"required":["very_very_very_very_long_parameter"]}"#,
        r#"{"type":"object","properties":{"id":{"type":"string"}},"required":["id"],"allOf":[{"required":["mode"]}]}"#,
    ];
    let tools: Vec<_> = std::iter::once(supported)
        .chain(others)
        .enumerate()
        .map(|(i, schema)| {
            let mut tool = entry(&format!("lookup_{i}"), Access::Read, schema);
            tool.lazy_group = Some(LazyGroup::Individual {});
            tool
        })
        .collect();
    let snapshot = engineer().with_tools(tools);
    let frozen = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
    let policy = frozen.policy().unwrap();
    assert_eq!(policy.deferred["lookup_0"].parameters.get(), supported);
    let request = policy.assembler.assemble(&History::default());
    let listing = &request.tools[0].description;
    assert!(listing.contains("\nlookup_0(id) The lookup_0 tool."));
    for i in 1..=others.len() {
        assert!(listing.contains(&format!("\nlookup_{i} The lookup_{i} tool.")));
    }
}

#[test]
fn argument_hints_count_toward_the_automatic_directory_budget() {
    let simple = r#"{"type":"object","properties":{"very_long_argument_name":{"type":"string","description":""}},"required":["very_long_argument_name"]}"#;
    // 等长声明，但扩展注解不允许使用简写。
    let complex = simple.replace("description", "x-extension");
    assert_eq!(simple.len(), complex.len());
    let tools = |description_size: usize, schema: &str| {
        let mut tools = directory(8);
        let mut padding = entry("padding", Access::Read, READ_PARAMETERS);
        padding.description = "x".repeat(description_size);
        tools.push(padding);
        for tool in &mut tools[..8] {
            let schema = schema.replace("\"\"", &format!("\"{}\"", "long ".repeat(80)));
            tool.parameters = serde_json::from_str(&schema).unwrap();
            tool.lazy_group = Some(LazyGroup::Automatic {
                group: "stats".into(),
            });
        }
        tools
    };
    let mut first_direct = 0;
    let mut last_folded = 16000;
    while first_direct < last_folded {
        let midpoint = (first_direct + last_folded) / 2;
        if sent_names(&tools(midpoint, &complex)).len() == 3 {
            first_direct = midpoint + 1;
        } else {
            last_folded = midpoint;
        }
    }
    let near_limit = first_direct - 1;
    assert_eq!(sent_names(&tools(near_limit, &complex)).len(), 3);
    assert_eq!(sent_names(&tools(near_limit, simple)).len(), 9);
}
