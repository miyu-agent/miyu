//! 场景：本机和 harness、权限规则两块常量事实（施工 SF-1，`facts/host.rs`）。第一轮在环境前后各注入一块，第二轮不再带；回合中途
//! 压缩以后，没有新的 `turn.started`，下一次主请求就补上，排在检查点后面，不夹在工具调用和它的结果之间。

use super::compaction::line;
use super::*;
use crate::facts::{CHANNEL, Channels, Gates, Identity};
use crate::session::Compaction;
use crate::session::Limits;
use std::collections::BTreeMap;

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
    outline: None,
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
            lead: Vec::new(),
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
    // 压完的那一次主请求就带上了：检查点以后是她还没看过的那一步，和它们。
    let (_, request) = &stage.requests()[2];
    assert_eq!(
        listed_request(request),
        "8 message.assistant\n9 model.called\n10 tool.result\n11 model.called\n13 context.injected\n14 context.injected\n15 context.injected\n16 context.injected\n"
    );
}

/// 场所说明、「关于你」也排在最前（施工 SF-2）：回合中途压缩以后同样补上，排在 `host` 前面。
#[test]
fn compacted_in_the_middle_of_a_turn_the_lead_comes_back_first() {
    let make = || {
        let mut policy = policy();
        policy.compaction = Some(COMPACTION);
        let lead = |kind: &str| crate::facts::Note {
            kind: kind.to_string(),
            text: Some(format!("<{kind}/>")),
            off: None,
            changed: None,
        };
        policy.facts = policy.facts.with_statics(crate::facts::Statics {
            host: Some("<h/>".to_string()),
            lead: vec![lead("venue"), lead("profile")],
            ..crate::facts::Statics::default()
        });
        policy
    };
    let mut stage = Stage::new(make, environment("~/src/miyu"), at(0));
    line(&mut stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("看完了。").reports(10),
    ]);
    stage.tools([Play::Done("lib.rs".to_string())]);
    stage.say("看看");
    let injected = |lines: &[String]| -> Vec<String> {
        lines
            .iter()
            .filter(|line| line.contains("context.injected"))
            .map(|line| line.split_whitespace().nth(1).unwrap_or("").to_string())
            .collect()
    };
    let story = story(&stage);
    let at = story
        .iter()
        .position(|line| line.contains("context.compacted"))
        .expect("压缩了");
    let first = [
        "context.injected:venue",
        "context.injected:profile",
        "context.injected:host",
        "context.injected:env",
        "context.injected:permission",
    ];
    assert_eq!(injected(&story[..at]), first, "第一轮开头");
    assert_eq!(injected(&story[at..]), first, "压完补上，先后一样");
}

/// 带常量事实、模型和对话场合、会压缩的替身（施工 SF-1 补）。
fn with_channels(gates: Gates, channels: Option<Channels>, tail: u64) -> Stage {
    let make = move || {
        let mut policy = policy();
        policy.compaction = Some(Compaction { tail, ..COMPACTION });
        policy.facts = policy
            .facts
            .with_model(Some(r#"<m n="{name}"/>"#))
            .unwrap()
            .with_channels(channels.clone())
            .with_gates(gates, None, None)
            .unwrap()
            .with_statics(crate::facts::Statics {
                host: Some("<h/>".to_string()),
                permission_rule: Some("<r/>".to_string()),
                notes: Vec::new(),
                lead: Vec::new(),
            });
        policy
    };
    Stage::new(make, environment("~/src/miyu"), at(0))
}

fn channels() -> Channels {
    Channels {
        heads: BTreeMap::from([
            ("tui".to_string(), "<c>tui</c>".to_string()),
            ("web".to_string(), "<c>web</c>".to_string()),
        ]),
        other: "<c>other</c>".to_string(),
        nobody: "<c>nobody</c>".to_string(),
    }
}

fn by(json: &str) -> By {
    serde_json::from_str(json).unwrap()
}

/// 设压缩线，同时带上模型身份，好验证 `channel` 排在 `model` 后面。
fn line_with_model(stage: &mut Stage, window: u64) {
    stage.limits_with(Limits {
        model: crate::testkit::model(),
        window: Some(window),
        max_output: Some(10),
        images: None,
        blind: false,
        identity: Some(Identity {
            provider: "P".to_string(),
            model: "m1".to_string(),
            effort: "default".to_string(),
            preset: "none".to_string(),
        }),
    });
}

/// 某次压缩之后、到这一轮结束前日志里内核注入的 `channel` 块原文。
fn channels_after_compaction(stage: &Stage) -> Vec<String> {
    stage
        .log()
        .iter()
        .skip_while(|event| !matches!(event.body, Body::ContextCompacted(_)))
        .skip(1)
        .filter_map(|event| match &event.body {
            Body::ContextInjected(fact)
                if event.by == By::Kernel && fact.kind.as_str() == CHANNEL =>
            {
                Some(fact.text.clone())
            }
            _ => None,
        })
        .collect()
}

/// 某次请求里带上的 `channel` 块原文（按在请求消息里出现的顺序）。
fn request_channels(stage: &Stage, request_index: usize) -> Vec<String> {
    let (_, request) = &stage.requests()[request_index];
    listed_request(request)
        .lines()
        .filter_map(|line| {
            let seq_num: u64 = line.split_whitespace().next()?.parse().ok()?;
            let event = stage.log().iter().find(|e| e.seq.get() == seq_num)?;
            match &event.body {
                Body::ContextInjected(fact)
                    if event.by == By::Kernel && fact.kind.as_str() == CHANNEL =>
                {
                    Some(fact.text.clone())
                }
                _ => None,
            }
        })
        .collect()
}

#[test]
fn compacted_mid_turn_from_tui_refills_channel_after_model_and_next_turn_does_not_repeat() {
    let mut stage = with_channels(Gates::default(), Some(channels()), 0);
    line_with_model(&mut stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("看完了。").reports(10),
        Line::says("好的。").reports(10),
    ]);
    stage.tools([Play::Done("lib.rs".to_string())]);
    let tui = by(r#"{"kind":"person","head":"tui"}"#);
    stage.says_as(tui.clone(), "看看");

    let after: Vec<String> = story(&stage)
        .into_iter()
        .skip_while(|line| !line.contains("context.compacted"))
        .collect();
    assert_eq!(
        after,
        [
            "14 context.compacted kernel t3",
            "15 context.injected:host kernel t3",
            "16 context.injected:env kernel t3",
            "17 context.injected:permission_rule kernel t3",
            "18 context.injected:permission kernel t3",
            "19 context.injected:model kernel t3",
            "20 context.injected:channel kernel t3",
            "21 message.assistant model t3",
            "22 model.called:ok kernel t3",
            "23 turn.ended:completed kernel t3",
        ]
    );
    // 压完后的下一次主请求恰好一块 channel，内容对，且不在工具调用与结果之间。
    assert_eq!(request_channels(&stage, 2), ["<c>tui</c>"]);
    let (_, req) = &stage.requests()[2];
    assert_eq!(
        listed_request(req),
        "10 message.assistant\n11 model.called\n12 tool.result\n13 model.called\n15 context.injected\n16 context.injected\n17 context.injected\n18 context.injected\n19 context.injected\n20 context.injected\n"
    );

    // 下一轮同一来源：不重复发 channel。
    stage.says_as(tui, "继续");
    assert_eq!(channels_after_compaction(&stage), ["<c>tui</c>"]);
}

#[test]
fn compacted_mid_turn_from_schedule_refills_nobody_channel() {
    let mut stage = with_channels(Gates::default(), Some(channels()), 0);
    line_with_model(&mut stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("巡检完。").reports(10),
    ]);
    stage.tools([Play::Done("lib.rs".to_string())]);
    let schedule = by(r#"{"kind":"schedule","schedule":"nightly","loop":"fixed"}"#);
    stage.says_as(schedule, "巡检");

    assert_eq!(request_channels(&stage, 2), ["<c>nobody</c>"]);
    assert_eq!(channels_after_compaction(&stage), ["<c>nobody</c>"]);
}

#[test]
fn compacted_mid_turn_skips_channel_when_gate_off_or_venue_session() {
    // 开关关着：一块都没有。
    let off = Gates {
        channel: false,
        ..Gates::default()
    };
    let mut gated = with_channels(off, Some(channels()), 0);
    line_with_model(&mut gated, 100);
    gated.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("好。").reports(10),
    ]);
    gated.tools([Play::Done("lib.rs".to_string())]);
    gated.says_as(by(r#"{"kind":"person","head":"tui"}"#), "看看");
    assert!(request_channels(&gated, 2).is_empty());
    assert!(channels_after_compaction(&gated).is_empty());

    // 场所会话（无 channel 模板）：一块都没有。
    let mut venue = with_channels(Gates::default(), None, 0);
    line_with_model(&mut venue, 100);
    venue.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("好。").reports(10),
    ]);
    venue.tools([Play::Done("lib.rs".to_string())]);
    venue.says_as(by(r#"{"kind":"person","head":"tui"}"#), "看看");
    assert!(request_channels(&venue, 2).is_empty());
    assert!(channels_after_compaction(&venue).is_empty());
}

#[test]
fn compacted_mid_turn_does_not_repeat_when_channel_stays_in_kept_tail() {
    // 留出足够的尾巴预算：第二轮中途压缩只压掉第一轮，第二轮开头的 <c>tui</c> 留在尾巴里，不重复发。
    let mut stage = with_channels(Gates::default(), Some(channels()), 200);
    stage.limits(Some(100_000), Some(10));
    stage.model([Line::says("第一轮好。").reports(10)]);
    stage.says_as(by(r#"{"kind":"person","head":"web"}"#), "先聊一句");

    line_with_model(&mut stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("第二轮完。").reports(10),
    ]);
    stage.tools([Play::Done("lib.rs".to_string())]);
    stage.says_as(by(r#"{"kind":"person","head":"tui"}"#), "换终端看");

    // 压缩之后不再补新的 channel 块，但下一次主请求里仍恰好有一块 <c>tui</c>（来自保留的尾巴）。
    assert!(
        channels_after_compaction(&stage).is_empty(),
        "尾巴里已有 <c>tui</c>，压缩后不重复补"
    );
    assert_eq!(request_channels(&stage, 3), ["<c>tui</c>"]);
}

#[test]
fn manual_compaction_does_not_refill_channel_and_next_turn_does() {
    let mut stage = with_channels(Gates::default(), Some(channels()), 0);
    line_with_model(&mut stage, 100_000);
    let tui = by(r#"{"kind":"person","head":"tui"}"#);
    stage.model([Line::says("第一轮。").reports(10)]);
    stage.says_as(tui.clone(), "hi");

    stage.model([Line::says("S1")]);
    stage.request_compaction(None);
    assert!(
        channels_after_compaction(&stage).is_empty(),
        "手动压缩不补 channel"
    );

    // 下一轮开头照常补上 channel。
    stage.model([Line::says("第二轮。").reports(10)]);
    stage.says_as(tui, "继续");
    assert_eq!(channels_after_compaction(&stage), ["<c>tui</c>"]);
}
