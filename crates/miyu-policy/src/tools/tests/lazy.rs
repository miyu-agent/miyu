//! 只有节约的字节够多才合并（设计 25 W11）。

use super::*;

fn directory(n: usize) -> Vec<ToolEntry> {
    (0..n)
        .map(|i| {
            let mut tool = entry(&format!("lookup_{i}"), Access::Read, READ_PARAMETERS);
            tool.description
                .push_str(&format!("\n{}", "detail ".repeat(80)));
            tool.lazy_group = Some("stats".into());
            tool
        })
        .collect()
}

#[test]
fn small_groups_expensive_directories_and_collisions_stay_whole() {
    let mut tiny = directory(3);
    for tool in &mut tiny {
        tool.description.clear();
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
        tool.lazy_group = Some("other".into());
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
    assert!(!listing.contains("detail"));
    assert_eq!(listing.lines().count(), 39);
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
