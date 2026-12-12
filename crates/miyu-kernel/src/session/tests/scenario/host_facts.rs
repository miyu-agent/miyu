//! 场景：本机和 harness、权限规则两块常量事实（施工 SF-1，`facts/host.rs`）。第一轮在环境前后各注入一块，第二轮不再带；回合中途
//! 压缩以后，没有新的 `turn.started`，下一次主请求就补上，排在检查点后面，不夹在工具调用和它的结果之间。

use super::compaction::line;
use super::*;
use crate::session::Compaction;

/// 和 `scenario/compaction.rs` 一样的压缩的数：尾巴的预算是 0。
const COMPACTION: Compaction = Compaction {
    reserve_cap: 10,
    margin: 10,
    line_percent: 100,
    margin_percent: 100,
    tail: 0,
    lead: 0,
    price: crate::estimate::Flat {
        image: 50,
        file: 50,
    },
    rebuild: None,
    pause: None,
    shorten: None,
    isolate: false,
};

/// 带两块常量事实、会压缩的替身。
fn hosting() -> Stage {
    let make = || {
        let mut policy = policy();
        policy.compaction = Some(COMPACTION);
        policy.facts = policy.facts.with_statics(crate::facts::Statics {
            host: Some("<h/>".to_string()),
            permission_rule: Some("<r/>".to_string()),
            notes: Vec::new(),
        });
        policy
    };
    Stage::new(make, environment("~/src/miyu"), at(0))
}

#[test]
fn the_first_turn_carries_them_once_and_the_next_one_does_not() {
    let mut stage = hosting();
    stage.model([Line::says("好。"), Line::says("嗯。")]);
    stage.say("hi");
    stage.say("再说一句");
    let kinds: Vec<String> = story(&stage)
        .into_iter()
        .filter(|line| line.contains("context.injected"))
        .collect();
    assert_eq!(
        kinds,
        [
            "4 context.injected:host kernel t3",
            "5 context.injected:env kernel t3",
            "6 context.injected:permission_rule kernel t3",
            "7 context.injected:permission kernel t3",
        ]
    );
}

#[test]
fn compacted_in_the_middle_of_a_turn_they_come_back_before_the_next_request() {
    let mut stage = hosting();
    line(&mut stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("看完了。").reports(10),
    ]);
    stage.tools([Play::Done("lib.rs".to_string())]);
    stage.say("看看");
    let story = story(&stage);
    let after: Vec<&str> = story
        .iter()
        .skip_while(|line| !line.contains("context.compacted"))
        .map(String::as_str)
        .collect();
    assert_eq!(
        after,
        [
            "12 context.compacted kernel t3",
            "13 context.injected:host kernel t3",
            "14 context.injected:env kernel t3",
            "15 context.injected:permission_rule kernel t3",
            "16 context.injected:permission kernel t3",
            "17 message.assistant model t3",
            "18 model.called:ok kernel t3",
            "19 turn.ended:completed kernel t3",
        ]
    );
    // 压完的那一次主请求就带上了：检查点以后只有它们。
    let (_, request) = &stage.requests()[2];
    assert_eq!(
        listed_request(request),
        "11 model.called\n13 context.injected\n14 context.injected\n15 context.injected\n16 context.injected\n"
    );
}
