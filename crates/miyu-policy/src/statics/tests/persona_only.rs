//! `layout` 2（施工 SF-2）：场所说明、「关于你」、MCP 服务的说明不进 system，成了事实 `venue`、`profile`、`mcp`；前两块排在
//! 最前、照预设的开关，MCP 的排在知识库目录后面、一段都没有了说关闭那一句。1 的快照照旧拼在 system 里，字节不变。

use std::collections::BTreeMap;

use super::*;

const VENUE: &str = "You are a subagent.\n";
const PROFILE: &str = "<user>\nname: 小林\n</user>";
const GITHUB: &str = "<mcp-instructions server=\"github\">\nUse issues.\n</mcp-instructions>";
const ZOTERO: &str = "<mcp-instructions server=\"zotero\">\nCite.\n</mcp-instructions>";

/// 扩展放的一段、两个服务的说明（键故意倒着插，照键排）。
fn appended() -> BTreeMap<String, String> {
    [
        ("mcp:zotero", ZOTERO),
        ("memes", "Send memes."),
        ("mcp:github", GITHUB),
    ]
    .into_iter()
    .map(|(key, text)| (key.to_string(), text.to_string()))
    .collect()
}

/// 带工具、场所说明、「关于你」、扩展的段和 MCP 说明的一份快照，摆法 `layout`。
fn built(layout: u8) -> Snapshot {
    let mut snapshot = crate::test_support::engineer();
    snapshot.layout = layout;
    snapshot.core.facts.off = Some(off());
    snapshot
        .with_tools(vec![
            serde_json::from_str(
                r#"{"name":"read","description":"Read.","parameters":{"type":"object"},"access":"read"}"#,
            )
            .unwrap(),
        ])
        .with_venue(VENUE)
        .with_profile(Some(PROFILE.to_string()))
        .with_core_lines(&lines(), "Arch Linux", Shown::default())
        .with_appended(appended())
}

fn notes(notes: &[miyu_kernel::facts::Note]) -> Vec<(&str, Option<&str>)> {
    notes
        .iter()
        .map(|note| (note.kind.as_str(), note.text.as_deref()))
        .collect()
}

#[test]
fn only_the_persona_and_the_extension_stay_in_the_system() {
    let snapshot = built(2);
    assert_eq!(
        snapshot.system,
        "You are a helpful software engineer.\n\nSend memes."
    );
    assert_eq!(
        snapshot.core.facts.venue.as_deref(),
        Some(VENUE.trim_end()),
        "照拼 system 的规矩去掉末尾空白"
    );
    assert_eq!(snapshot.appended, appended(), "MCP 的照旧钉在快照里");
    let statics = snapshot.statics();
    assert_eq!(
        notes(&statics.lead),
        [
            ("venue", Some(VENUE)),
            ("profile", Some("<user>\nname: 小林\n</user>\n"))
        ]
    );
    let mcp = statics.notes.last().unwrap();
    assert_eq!(mcp.kind, "mcp");
    assert_eq!(
        mcp.text.as_deref(),
        Some(format!("{GITHUB}\n{ZOTERO}\n").as_str()),
        "照服务名排、一段一行"
    );
    assert_eq!(
        mcp.off.as_deref(),
        Some("<mcp-instructions>Off.</mcp-instructions>\n")
    );
    let kinds: Vec<String> = snapshot
        .policy()
        .unwrap()
        .facts
        .statics()
        .into_iter()
        .map(|fact| fact.kind.as_str().to_string())
        .collect();
    assert_eq!(
        kinds,
        ["venue", "profile", "host", "mcp", "permission_rule"],
        "排在最前的两块、本机、说明、权限规则"
    );
}

#[test]
fn the_switches_leave_out_the_venue_and_the_profile() {
    let mut snapshot = built(2);
    snapshot.preset = Some(crate::PresetPin {
        id: "quiet".to_string(),
        off: vec!["env-profile".to_string(), "env-venue".to_string()],
        digest: None,
        absent: Vec::new(),
    });
    assert_eq!(
        notes(&snapshot.statics().lead),
        [("venue", None), ("profile", None)]
    );
    snapshot.preset.as_mut().unwrap().off = vec!["env-venue".to_string()];
    assert_eq!(
        notes(&snapshot.statics().lead),
        [
            ("venue", None),
            ("profile", Some("<user>\nname: 小林\n</user>\n"))
        ],
        "两个开关各管各的"
    );
}

#[test]
fn layout_one_keeps_them_in_the_system_byte_for_byte() {
    let snapshot = built(1);
    assert_eq!(
        snapshot.system,
        format!(
            "You are a helpful software engineer.\n\n{}\n\n{PROFILE}\n\n{GITHUB}\n\n{ZOTERO}\n\nSend memes.",
            VENUE.trim_end()
        ),
        "1 照旧：场所说明、「关于你」、扩展和 MCP 的段都在 system"
    );
    assert_eq!(snapshot.core.facts.venue, None);
    let statics = snapshot.statics();
    assert!(statics.lead.is_empty());
    assert!(statics.notes.iter().all(|note| note.kind != "mcp"));
    let bytes = String::from_utf8(snapshot.to_bytes()).unwrap();
    for absent in ["\"venue\"", "\"mcp\":\""] {
        assert!(!bytes.contains(absent), "1 的快照不写 {absent}：{bytes}");
    }
    let back = Snapshot::from_bytes(&snapshot.to_bytes()).unwrap();
    assert_eq!(back.to_bytes(), snapshot.to_bytes(), "读回来写出去一字不差");
}

#[test]
fn a_bare_snapshot_drops_the_venue() {
    let bare = built(2).bare();
    assert_eq!(bare.core.facts.venue, None);
    assert_eq!(bare.system, "");
}
