//! 场景：常驻的事实的另几样（施工 KF-1，接 `kept.rs`）：手动压缩那一轮不补、下一轮开头补；撤掉记它的那一轮就不常驻；载入、
//! 分叉以后照日志算回同一份；一个会话最多 16 种，第 17 种整批拒、什么都不记；没用过 `keep` 的会话请求和日志一字不差。

use super::kept::{SPOKEN, after_checkpoint, bridge, bridged, fact, in_request, keeping};
use super::*;
use crate::event::ContextInjected;

#[test]
fn manual_compaction_does_not_add_it_and_the_next_turn_does() {
    let mut stage = keeping(0);
    stage.limits(Some(100_000), None);
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    stage.model([Line::says("好。")]);
    stage.say("hi");
    stage.model([Line::says("S1")]);
    stage.request_compaction(None);
    assert!(
        !after_checkpoint(&stage)
            .iter()
            .any(|line| line.contains(":voice")),
        "手动压缩那一轮不补：{:?}",
        after_checkpoint(&stage)
    );
    stage.model([Line::says("嗯。")]);
    stage.say("继续");
    let after = after_checkpoint(&stage);
    assert!(
        after
            .iter()
            .any(|line| line.contains("context.injected:voice voice t")),
        "下一轮开头补：{after:?}"
    );
    let k = stage.requests().len() - 1;
    assert_eq!(in_request(&stage, k, "voice"), [SPOKEN]);
}

#[test]
fn undoing_the_turn_that_noted_it_drops_it() {
    let mut stage = stage();
    stage.model([Line::says("好。")]);
    stage.say("hi");
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("记下了。"),
        Line::says("在。"),
    ]);
    stage.tools([Play::done("lib.rs").held()]);
    stage.say("念出来");
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    let held = stage.held_tools()[0];
    stage.release_tool(held);
    let noted = stage
        .log()
        .iter()
        .find(|event| event.by == bridge())
        .expect("记下了");
    let turn = noted.turn.expect("带这一轮");
    let undone = stage.revert(turn);
    assert!(matches!(
        stage.outcome(&undone),
        Some(Outcome::Accepted { .. })
    ));
    stage.request_clear();
    stage.say("清空了");
    let k = stage.requests().len() - 1;
    assert!(
        in_request(&stage, k, "voice").is_empty(),
        "撤掉了记它的那一轮，不常驻：{:?}",
        after_checkpoint(&stage)
    );
}

#[test]
fn after_loading_the_same_set_comes_back() {
    let mut stage = stage();
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    stage.note_as(bridge(), vec![fact("live", "<live/>\n", true)]);
    stage.model([Line::says("好。"), Line::says("嗯。")]);
    stage.say("hi");
    stage.crash();
    stage.request_clear();
    stage.say("清空了");
    let k = stage.requests().len() - 1;
    assert_eq!(in_request(&stage, k, "voice"), [SPOKEN]);
    assert_eq!(in_request(&stage, k, "live"), ["<live/>\n"]);
    let tail: Vec<String> = after_checkpoint(&stage)
        .into_iter()
        .filter(|line| line.contains(" voice t"))
        .collect();
    assert_eq!(tail.len(), 2, "照序号先 voice 后 live：{tail:?}");
    assert!(
        tail[0].contains(":voice") && tail[1].contains(":live"),
        "{tail:?}"
    );
}

#[test]
fn a_forked_session_inherits_it() {
    let mut parent = stage();
    parent.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    parent.model([Line::says("好。")]);
    parent.say("你好");
    let mut line = Stage::forked(
        policy,
        environment("~/src/miyu"),
        at(30),
        parent.log(),
        None,
    );
    line.model([Line::says("支线在。"), Line::says("清空了。")]);
    line.say("支线的第一句");
    line.request_clear();
    line.say("清空了");
    assert_eq!(
        bridged(&line, "voice").len(),
        1,
        "支线自己的日志里补了一块：{:?}",
        story(&line)
    );
}

/// 第 `n` 种常驻的。
fn kind(n: usize) -> ContextInjected {
    fact(&format!("k{n}"), "<k/>\n", true)
}

#[test]
fn the_seventeenth_kind_is_refused_and_nothing_is_recorded() {
    let mut stage = stage();
    let sixteen: Vec<ContextInjected> = (0..16).map(kind).collect();
    let taken = stage.note_as(bridge(), sixteen);
    assert!(matches!(
        stage.outcome(&taken),
        Some(Outcome::Accepted { .. })
    ));
    let before = stage.log().len();
    // 改一种的原文、撤回一种以后再加一种，都不超。
    let refused = stage.note_as(
        bridge(),
        vec![
            fact("k0", "<k0/>\n", true),
            kind(16),
            fact("k1", "<k/>\n", false),
        ],
    );
    assert_eq!(
        stage.outcome(&refused),
        Some(&Outcome::rejected(Reason::TooManyStanding { index: 1 })),
        "第二块是第 17 种"
    );
    assert_eq!(stage.log().len(), before, "整批不记");
    let swapped = stage.note_as(bridge(), vec![fact("k1", "<k/>\n", false), kind(16)]);
    assert!(
        matches!(stage.outcome(&swapped), Some(Outcome::Accepted { .. })),
        "撤回一种再加一种收"
    );
    let respond = stage.respond_with(&[], vec![kind(17)]);
    assert_eq!(
        stage.outcome(&respond),
        Some(&Outcome::rejected(Reason::TooManyStanding { index: 0 })),
        "session.respond 照同一条查"
    );
}

#[test]
fn without_keep_nothing_changes() {
    let run = || {
        let mut stage = keeping(0);
        stage.note_as(bridge(), vec![fact("voice", SPOKEN, false)]);
        super::compaction::line(&mut stage, 100);
        stage.model([
            Line::calls("", &[("read", "{}")]),
            Line::says("S1"),
            Line::says("看完了。").reports(10),
        ]);
        stage.tools([Play::Done("lib.rs".to_string())]);
        stage.say("看看");
        stage.request_clear();
        stage.model([Line::says("嗯。")]);
        stage.say("清空了");
        stage
    };
    let stage = run();
    assert!(
        !story(&stage)[2..]
            .iter()
            .any(|line| line.contains(":voice")),
        "不带 keep 的不补：{:#?}",
        story(&stage)
    );
    let text = serde_json::to_string(&stage.log()[1]).unwrap();
    assert!(!text.contains("keep"), "日志不带这一格：{text}");
}
