//! 快照交给内核的常量事实（施工 SF-1 第二步）：新摆法里几段说明不进 system、照先后排好；关了的带关闭那一句；技能目录带变了的外壳；
//! 旧摆法一块都没有、system 照旧拼。

use super::*;
use crate::CoreLines;
use crate::shown::Shown;

pub(super) fn lines() -> CoreLines {
    CoreLines {
        permission: "Rule.\n".to_string(),
        machine: "Runs {os}.\n".to_string(),
        harness: "You run in v1.".to_string(),
        style_lock: String::new(),
        clicall: "Scripts.\n".to_string(),
        show: "Show.\n".to_string(),
    }
}

pub(super) fn off() -> OffTexts {
    OffTexts {
        clicall: "<clicall>Off.</clicall>\n".to_string(),
        show: "<show>Off.</show>\n".to_string(),
        hosted: "<hosted-tools>Off.</hosted-tools>\n".to_string(),
        knowledge: "<knowledge>Off.</knowledge>\n".to_string(),
        skills_open: "<skills-changed>\n".to_string(),
        skills_close: "</skills-changed>\n".to_string(),
        skills_none: "None.\n".to_string(),
        mcp: "<mcp-instructions>Off.</mcp-instructions>\n".to_string(),
    }
}

/// 拼一份快照：`layout`，几段说明都开着。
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
        .with_core_lines(&lines(), "Arch Linux", Shown::default())
        .with_provider_search(None, Some("Hosted."))
        .with_clicall(&lines(), true)
        .with_show(&lines(), true)
        .with_skills(Some("Skills: a.".to_string()))
        .with_knowledge(Some("Bases: b.".to_string()))
}

#[test]
fn the_new_layout_keeps_the_notes_out_of_the_system_in_their_order() {
    let snapshot = built(1);
    assert_eq!(snapshot.system, "You are a helpful software engineer.");
    let statics = snapshot.statics();
    let notes: Vec<(&str, Option<&str>)> = statics
        .notes
        .iter()
        .map(|note| (note.kind.as_str(), note.text.as_deref()))
        .collect();
    assert_eq!(
        notes,
        [
            ("clicall", Some("Scripts.\n")),
            ("show", Some("Show.\n")),
            ("hosted", Some("Hosted.\n")),
            ("skills", Some("Skills: a.\n")),
            ("knowledge", Some("Bases: b.\n")),
        ]
    );
    let skills = &statics.notes[3];
    assert_eq!(
        skills.off.as_deref(),
        Some("<skills-changed>\nNone.\n</skills-changed>\n")
    );
    assert_eq!(
        statics.notes[0].off.as_deref(),
        Some("<clicall>Off.</clicall>\n")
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
        [
            "host",
            "clicall",
            "show",
            "hosted",
            "skills",
            "knowledge",
            "permission_rule"
        ]
    );
}

#[test]
fn the_old_layout_still_puts_them_into_the_system_and_has_no_statics() {
    let snapshot = built(0);
    for piece in [
        "Rule.",
        "Scripts.",
        "Show.",
        "Hosted.",
        "Skills: a.",
        "Bases: b.",
    ] {
        assert!(
            snapshot.system.contains(piece),
            "{piece}：{}",
            snapshot.system
        );
    }
    assert_eq!(snapshot.statics(), Statics::default());
    assert_eq!(snapshot.core.facts.off, None, "旧摆法不带关闭那几句");
    let bytes = String::from_utf8(snapshot.to_bytes()).unwrap();
    for absent in ["\"clicall\"", "\"show\"", "\"hosted\"", "\"off\""] {
        assert!(!bytes.contains(absent), "旧摆法不写 {absent}");
    }
}

mod persona_only;
