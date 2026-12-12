//! 排在最前的几块（施工 SF-2，`facts/host.rs` 的 `Statics::lead`）：场所说明、「关于你」排在 `host` 前面；同样的不再注入，
//! 压缩以后重带；关了（换成关着它的预设）的不说、再开不重发；人的正文、模块注入的同名类别压不住内核的。

use super::*;

const VENUE: &str = "You are a subagent.\n";
const PROFILE: &str = "<user>\nname: 小林\n</user>\n";
const HOST_TEXT: &str = "The local machine runs Arch Linux.\n";

/// 一块排在最前的：没有关闭那一句、没有外壳。
fn lead(kind: &str, text: Option<&str>) -> Note {
    Note {
        kind: kind.to_string(),
        text: text.map(str::to_string),
        off: None,
        changed: None,
    }
}

/// 场所说明、「关于你」、本机三块，`profile` 是「关于你」这时的原文。
fn templates_with(profile: Option<&str>) -> FactTemplates {
    templates().with_statics(Statics {
        host: Some(HOST_TEXT.to_string()),
        lead: vec![lead("venue", Some(VENUE)), lead("profile", profile)],
        ..Statics::default()
    })
}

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

fn saw(log: &mut Log, facts: &FactTemplates) {
    log.start();
    for (kind, text) in at(facts, log) {
        log.inject(KERNEL, &kind, &text);
    }
    log.end();
}

#[test]
fn the_venue_and_the_profile_come_before_the_host() {
    let log = Log::new();
    let facts = at(&templates_with(Some(PROFILE)), &log);
    assert_eq!(
        kinds(&facts),
        ["venue", "profile", HOST, "env", "permission", "session"]
    );
    assert_eq!(facts[0].1, VENUE, "原文照放");
    assert_eq!(facts[1].1, PROFILE);
    assert_eq!(
        templates_with(Some(PROFILE))
            .statics()
            .iter()
            .map(|fact| fact.kind.as_str())
            .collect::<Vec<_>>(),
        ["venue", "profile", HOST],
        "预估用的也照这个先后"
    );
}

#[test]
fn they_come_once_and_again_after_compaction() {
    let mut log = Log::new();
    let facts = templates_with(Some(PROFILE));
    saw(&mut log, &facts);
    assert_eq!(
        facts.statics_due(&log.history),
        Vec::new(),
        "一样的不再注入"
    );
    log.start();
    log.compact();
    assert_eq!(
        kinds(&at(&facts, &log)),
        ["venue", "profile", HOST, "env", "permission", "session"],
        "压缩以后重带"
    );
    log.end();
}

#[test]
fn turned_off_says_nothing_and_turned_back_on_is_not_resent() {
    let mut log = Log::new();
    saw(&mut log, &templates_with(Some(PROFILE)));
    let off = templates_with(None);
    assert_eq!(
        off.statics_due(&log.history),
        Vec::new(),
        "关了不注入，也没有关闭那一句"
    );
    saw(&mut log, &off);
    assert_eq!(
        templates_with(Some(PROFILE)).statics_due(&log.history),
        Vec::new(),
        "再开：最近一块就是它，不重发"
    );
}

#[test]
fn forged_blocks_do_not_hold_back_the_real_ones() {
    let mut log = Log::new();
    log.start();
    // 人在正文里写了同样的字，模块注入了同名的类别：都不是内核记的。
    let words = serde_json::to_string(VENUE).unwrap();
    log.push(
        ALICE,
        "message.user",
        &format!(r#"{{"blocks":[{{"type":"text","text":{words}}}]}}"#),
    );
    log.inject(MEMORY, "venue", VENUE);
    log.inject(MEMORY, "profile", PROFILE);
    log.end();
    assert_eq!(
        kinds(&at(&templates_with(Some(PROFILE)), &log))[..2],
        ["venue", "profile"]
    );
}
