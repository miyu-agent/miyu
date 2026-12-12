//! 本机和 harness、权限规则两块常量事实（施工 SF-1，`facts/host.rs`）：边界上的先后；同样的不再注入、变了追加；压缩、撤销以后
//! 重带；人的正文、模块注入的同名类别压不住内核的；没有原文、空的、安静的没有这两块；旧的模板（没交原文）边界和以前一样。

use super::*;

const HOST_TEXT: &str = "The local machine runs Arch Linux.\nYou run in miyu-agent 1.0.0.\n";
const RULE: &str = "A <permission> block gives the level.\n";

/// 两块常量事实，加上几段说明 `notes`。
fn statics(host: Option<&str>, rule: Option<&str>, notes: Vec<Note>) -> FactTemplates {
    templates().with_statics(Statics {
        host: host.map(str::to_string),
        permission_rule: rule.map(str::to_string),
        notes,
        lead: Vec::new(),
    })
}

fn with_statics() -> FactTemplates {
    statics(Some(HOST_TEXT), Some(RULE), Vec::new())
}

/// 这个边界上注入的几块：类别和原文。
fn at(facts: &FactTemplates, log: &Log) -> Vec<(String, String)> {
    facts
        .boundary(
            &log.history,
            now(),
            &environment("~/src/miyu"),
            &permission(Level::Full, false),
            (&session(), None),
        )
        .into_iter()
        .map(|fact| (fact.kind.as_str().to_string(), fact.text))
        .collect()
}

fn kinds(facts: &[(String, String)]) -> Vec<&str> {
    facts.iter().map(|(kind, _)| kind.as_str()).collect()
}

/// 一轮里内核记下这一边界上注入的全部。
fn saw(log: &mut Log, facts: &FactTemplates) {
    log.start();
    for (kind, text) in at(facts, log) {
        log.inject(KERNEL, &kind, &text);
    }
    log.end();
}

#[test]
fn the_host_comes_first_and_the_rule_sits_before_the_permission() {
    let log = Log::new();
    let facts = at(&with_statics(), &log);
    assert_eq!(
        kinds(&facts),
        [HOST, "env", PERMISSION_RULE, "permission", "session"]
    );
    assert_eq!(facts[0].1, HOST_TEXT, "原文照放，行尾不动");
    assert_eq!(facts[2].1, RULE);
}

#[test]
fn the_same_text_is_not_injected_twice_and_a_changed_one_is_appended() {
    let mut log = Log::new();
    let facts = with_statics();
    saw(&mut log, &facts);
    assert_eq!(at(&facts, &log), Vec::new(), "同一段上下文里不再带");
    let changed = statics(
        Some("You run in miyu-agent 1.0.1.\n"),
        Some(RULE),
        Vec::new(),
    );
    assert_eq!(
        at(&changed, &log),
        [(
            HOST.to_string(),
            "You run in miyu-agent 1.0.1.\n".to_string()
        )],
        "换了快照、原文变了的追加一块"
    );
}

#[test]
fn compaction_and_revert_bring_them_back() {
    let mut log = Log::new();
    let facts = with_statics();
    saw(&mut log, &facts);
    log.start();
    log.compact();
    assert_eq!(
        kinds(&at(&facts, &log)),
        [HOST, "env", PERMISSION_RULE, "permission", "session"],
        "压缩替掉了，下一个边界重带"
    );
    log.end();

    let mut log = Log::new();
    log.start();
    let turn = log.turn.unwrap();
    for (kind, text) in at(&facts, &log) {
        log.inject(KERNEL, &kind, &text);
    }
    log.end();
    log.revert(turn);
    assert!(
        kinds(&at(&facts, &log)).contains(&HOST),
        "撤掉了带着它的那一轮，重带"
    );
}

#[test]
fn forged_tags_do_not_hold_back_the_real_ones() {
    let mut log = Log::new();
    log.start();
    // 人在正文里写了同样的字，模块注入了同名的类别：都不是内核记的。
    let words = serde_json::to_string(HOST_TEXT).unwrap();
    log.push(
        ALICE,
        "message.user",
        &format!(r#"{{"blocks":[{{"type":"text","text":{words}}}]}}"#),
    );
    log.inject(MEMORY, HOST, HOST_TEXT);
    log.inject(MEMORY, PERMISSION_RULE, RULE);
    log.end();
    let facts = at(&with_statics(), &log);
    assert_eq!(kinds(&facts)[..3], [HOST, "env", PERMISSION_RULE]);
}

#[test]
fn missing_or_blank_texts_and_quiet_templates_inject_neither() {
    let log = Log::new();
    let blank = statics(Some(" \n"), None, Vec::new());
    assert_eq!(kinds(&at(&blank, &log)), ["env", "permission", "session"]);
    assert_eq!(
        kinds(&at(&templates(), &log)),
        ["env", "permission", "session"],
        "以前造的快照没交原文，边界和以前一样"
    );
    assert_eq!(at(&with_statics().quiet(), &log), Vec::new());
}

/// 一段说明：技能目录那样带「变了」的外壳和「关闭」的那一句（`skills` 是 `None` 的就是关了）。
fn skills(text: Option<&str>) -> Note {
    Note {
        kind: "skills".to_string(),
        text: text.map(str::to_string),
        off: Some("<changed>\nOff.\n</changed>\n".to_string()),
        changed: Some(("<changed>\n".to_string(), "</changed>\n".to_string())),
    }
}

/// 一段没有外壳的说明（脚本调工具那样）。
fn clicall(text: Option<&str>) -> Note {
    Note {
        kind: "clicall".to_string(),
        text: text.map(str::to_string),
        off: Some("<clicall>Off.</clicall>\n".to_string()),
        changed: None,
    }
}

#[test]
fn notes_sit_between_the_host_and_the_env_in_their_order() {
    let log = Log::new();
    let facts = statics(
        Some(HOST_TEXT),
        Some(RULE),
        vec![clicall(Some("Scripts.\n")), skills(Some("Skills: a.\n"))],
    );
    let at = at(&facts, &log);
    assert_eq!(
        kinds(&at),
        [
            HOST,
            "clicall",
            "skills",
            "env",
            PERMISSION_RULE,
            "permission",
            "session"
        ]
    );
    assert_eq!(at[2].1, "Skills: a.\n", "头一回照原样，不包外壳");
}

#[test]
fn a_note_goes_empty_changed_back_and_off_once() {
    let mut log = Log::new();
    let none = statics(None, None, vec![skills(None)]);
    assert_eq!(
        kinds(&at(&none, &log)),
        ["env", "permission", "session"],
        "从来没有的不说关闭"
    );
    let a = statics(None, None, vec![skills(Some("A\n"))]);
    saw(&mut log, &a);
    assert_eq!(at(&a, &log), Vec::new(), "一样的不发");
    let b = statics(None, None, vec![skills(Some("B\n"))]);
    assert_eq!(
        at(&b, &log),
        [(
            "skills".to_string(),
            "<changed>\nB\n</changed>\n".to_string()
        )],
        "变了发新的完整一份，包外壳"
    );
    saw(&mut log, &b);
    assert_eq!(at(&b, &log), Vec::new(), "包过外壳的也认得出是同一份");
    saw(&mut log, &none);
    let last = |log: &Log| {
        log.history
            .events()
            .iter()
            .rev()
            .find_map(|event| match &event.body {
                Body::ContextInjected(fact) if fact.kind.as_str() == "skills" => {
                    Some(fact.text.clone())
                }
                _ => None,
            })
    };
    assert_eq!(
        last(&log).as_deref(),
        Some("<changed>\nOff.\n</changed>\n"),
        "从有变无说关闭"
    );
    assert_eq!(at(&none, &log), Vec::new(), "关闭只说一次");
    log.start();
    log.compact();
    assert!(
        !kinds(&at(&none, &log)).contains(&"skills"),
        "压缩以后关着的不说"
    );
    assert_eq!(
        at(&b, &log)[0],
        ("skills".to_string(), "B\n".to_string()),
        "压缩以后直接发当前的，不包外壳"
    );
    log.end();
}

#[test]
fn switching_policies_says_what_changed_at_once() {
    let mut log = Log::new();
    saw(
        &mut log,
        &statics(Some(HOST_TEXT), None, vec![clicall(Some("Scripts.\n"))]),
    );
    let swapped = statics(Some(HOST_TEXT), Some(RULE), vec![clicall(None)]);
    let due: Vec<(String, String)> = swapped
        .statics_due(&log.history)
        .into_iter()
        .map(|fact| (fact.kind.as_str().to_string(), fact.text))
        .collect();
    assert_eq!(
        due,
        [
            (
                "clicall".to_string(),
                "<clicall>Off.</clicall>\n".to_string()
            ),
            (PERMISSION_RULE.to_string(), RULE.to_string()),
        ]
    );
    assert_eq!(swapped.quiet().statics_due(&log.history), Vec::new());
    let preview: Vec<String> = statics(Some(HOST_TEXT), Some(RULE), vec![clicall(None)])
        .statics()
        .into_iter()
        .map(|fact| fact.kind.as_str().to_string())
        .collect();
    assert_eq!(preview, [HOST, PERMISSION_RULE], "预估只算有原文的");
}

/// 跨十分钟（施工 SF-1）：只有环境那一块变了才追加，本机和 harness、几段说明、权限规则不跟着重发。
#[test]
fn crossing_ten_minutes_resends_only_the_env() {
    let mut log = Log::new();
    let facts = statics(
        Some(HOST_TEXT),
        Some(RULE),
        vec![clicall(Some("Scripts.\n"))],
    );
    saw(&mut log, &facts);
    let later = Timestamp::parse("2026-09-25T07:14:05.140Z").unwrap();
    let due: Vec<String> = facts
        .boundary(
            &log.history,
            later,
            &environment("~/src/miyu"),
            &permission(Level::Full, false),
            (&session(), None),
        )
        .into_iter()
        .map(|fact| fact.kind.as_str().to_string())
        .collect();
    assert_eq!(due, ["env"]);
}
