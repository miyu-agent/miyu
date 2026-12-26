//! 场景：常驻的事实（施工 KF-1，`internal/blueprint/kernel/request.md`「事实」第 8 条）。桥记的事实带 `keep` 的，压缩、清空以后
//! 内核照边界事实的规矩再注入一次：回合中途压完紧接着那一次请求就有，排在边界事实后面；尾巴里还在的不补；连压两次各一块；
//! 最近一块定原文，不带 `keep` 的撤回。撤销、载入、分叉、手动压缩、上限在 `kept_more.rs`。

use super::*;
use crate::event::ContextInjected;
use crate::id::{FactKind, ModuleId};
use crate::origin::Module;
use crate::session::Compaction;

/// 和 `scenario/compaction.rs` 一样的压缩的数，尾巴的预算照给的。
pub(super) fn keeping(tail: u64) -> Stage {
    let make = move || {
        let mut policy = policy();
        policy.compaction = Some(Compaction {
            reserve_cap: 10,
            margin: 10,
            line_percent: 100,
            margin_percent: 100,
            tail,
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
        });
        policy
    };
    Stage::new(make, environment("~/src/miyu"), at(0))
}

/// 记事实的桥。
pub(super) fn bridge() -> By {
    By::Module(Module {
        id: ModuleId::parse("voice").unwrap(),
    })
}

/// 一块 `kind` 类的事实，`keep` 照给的。
pub(super) fn fact(kind: &str, text: &str, keep: bool) -> ContextInjected {
    ContextInjected {
        kind: FactKind::parse(kind).unwrap(),
        text: text.to_string(),
        refs: Vec::new(),
        after: false,
        keep,
    }
}

/// 桥标了常驻的那一块：回答会被念出来。
pub(super) const SPOKEN: &str = "<spoken/>\n";

/// 日志里桥记的、`kind` 类的事实：序号、原文、带不带 `keep`。
pub(super) fn bridged(stage: &Stage, kind: &str) -> Vec<(u64, String, bool)> {
    stage
        .log()
        .iter()
        .filter_map(|event| match &event.body {
            Body::ContextInjected(fact) if event.by == bridge() && fact.kind.as_str() == kind => {
                Some((event.seq.get(), fact.text.clone(), fact.keep))
            }
            _ => None,
        })
        .collect()
}

/// 第 `k` 次请求里带着的桥记的 `kind` 类事实的原文，照请求里的先后。
pub(super) fn in_request(stage: &Stage, k: usize, kind: &str) -> Vec<String> {
    let (_, request) = &stage.requests()[k];
    listed_request(request)
        .lines()
        .filter_map(|line| {
            let seq: u64 = line.split_whitespace().next()?.parse().ok()?;
            let event = stage.log().iter().find(|event| event.seq.get() == seq)?;
            match &event.body {
                Body::ContextInjected(fact)
                    if event.by == bridge() && fact.kind.as_str() == kind =>
                {
                    Some(fact.text.clone())
                }
                _ => None,
            }
        })
        .collect()
}

/// 最后一次检查点以后的几行。
pub(super) fn after_checkpoint(stage: &Stage) -> Vec<String> {
    let story = story(stage);
    let at = story
        .iter()
        .rposition(|line| line.contains("context.compacted"))
        .expect("压缩过");
    story[at..].to_vec()
}

/// 闲着时桥记一块常驻的，再交压缩线 100，说一句：第一次请求报 110，读完以后的那一次先压。
fn compacted_mid_turn(stage: &mut Stage) {
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    super::compaction::line(stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("看完了。").reports(10),
    ]);
    stage.tools([Play::Done("lib.rs".to_string())]);
    stage.say("看看");
}

#[test]
fn compacted_mid_turn_it_is_back_before_the_very_next_request() {
    let mut stage = keeping(0);
    compacted_mid_turn(&mut stage);
    assert_eq!(
        after_checkpoint(&stage),
        [
            "11 context.compacted kernel t4",
            "12 context.injected:env kernel t4",
            "13 context.injected:permission kernel t4",
            "14 context.injected:voice voice t4",
            "15 message.assistant model t4",
            "16 model.called:ok kernel t4",
            "17 turn.ended:completed kernel t4",
        ],
        "紧跟在边界事实后面，记成桥"
    );
    assert_eq!(
        bridged(&stage, "voice"),
        [
            (2, SPOKEN.to_string(), true),
            (14, SPOKEN.to_string(), true)
        ],
        "补的那一块原文一样、带 keep"
    );
    let (refilled, env) = (&stage.log()[13], &stage.log()[11]);
    assert_eq!(refilled.cause, env.cause, "cause 是这一轮的，同边界事实");
    assert_eq!(
        in_request(&stage, 0, "voice"),
        [SPOKEN],
        "压之前那一次有原来那一块"
    );
    assert_eq!(
        in_request(&stage, 2, "voice"),
        [SPOKEN],
        "压完紧接着那一次就有"
    );
}

#[test]
fn still_in_the_kept_tail_it_is_not_sent_twice() {
    let mut stage = keeping(200);
    stage.limits(Some(100_000), Some(10));
    stage.model([Line::says("第一轮好。").reports(10)]);
    stage.say("先聊一句");
    super::compaction::line(&mut stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("第二轮完。").reports(10),
    ]);
    stage.tools([Play::done("lib.rs").held()]);
    stage.say("看看");
    // 工具跑着时桥记下：它跟着这一组，压的时候在尾巴里。
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    let held = stage.held_tools()[0];
    stage.release_tool(held);
    let compacted = after_checkpoint(&stage);
    assert!(
        !compacted.iter().any(|line| line.contains(":voice")),
        "尾巴里还在，不补：{compacted:?}"
    );
    let last = stage.requests().len() - 1;
    assert_eq!(in_request(&stage, last, "voice"), [SPOKEN], "请求里一块");
}

#[test]
fn two_compactions_in_a_row_leave_one_copy_after_each() {
    let mut stage = keeping(0);
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    super::compaction::line(&mut stage, 100);
    stage.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::calls("", &[("read", "{}")]),
        Line::says("S2"),
        Line::says("都看完了。").reports(10),
    ]);
    stage.tools([
        Play::Done("lib.rs".to_string()),
        Play::Done("main.rs".to_string()),
    ]);
    stage.say("看看");
    let compactions = stage
        .log()
        .iter()
        .filter(|event| matches!(event.body, Body::ContextCompacted(_)))
        .count();
    assert_eq!(compactions, 2, "{:#?}", story(&stage));
    assert_eq!(
        bridged(&stage, "voice").len(),
        3,
        "原来一块，每压一次补一块"
    );
    for k in [0, 2, 4] {
        assert_eq!(
            in_request(&stage, k, "voice"),
            [SPOKEN],
            "第 {k} 次请求一块"
        );
    }
}

#[test]
fn the_latest_text_wins_and_a_plain_note_withdraws_it() {
    let mut stage = stage();
    stage.note_as(bridge(), vec![fact("voice", "<spoken a/>\n", true)]);
    stage.model([Line::says("好。"), Line::says("嗯。"), Line::says("在。")]);
    stage.say("hi");
    stage.note_as(bridge(), vec![fact("voice", "<spoken b/>\n", true)]);
    stage.request_clear();
    stage.say("清空了");
    let k = stage.requests().len() - 1;
    assert_eq!(
        in_request(&stage, k, "voice"),
        ["<spoken b/>\n"],
        "照最近那一块"
    );
    stage.note_as(bridge(), vec![fact("voice", "<written/>\n", false)]);
    stage.request_clear();
    stage.say("又清空了");
    let k = stage.requests().len() - 1;
    assert!(
        in_request(&stage, k, "voice").is_empty(),
        "撤回了，清空以后不补：{:?}",
        after_checkpoint(&stage)
    );
}

#[test]
fn after_a_clear_the_next_turn_carries_it_after_the_boundary_facts() {
    let mut stage = stage();
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    stage.model([Line::says("好。"), Line::says("嗯。")]);
    stage.say("hi");
    stage.request_clear();
    stage.say("清空了");
    let after = after_checkpoint(&stage);
    assert_eq!(
        after[..6],
        [
            "11 context.compacted kernel t10",
            "12 turn.ended:completed kernel t10",
            "13 message.user person",
            "14 turn.started kernel t14",
            "15 context.injected:env kernel t14",
            "16 context.injected:permission kernel t14",
        ]
    );
    assert_eq!(after[6], "17 context.injected:voice voice t14");
    let k = stage.requests().len() - 1;
    assert_eq!(in_request(&stage, k, "voice"), [SPOKEN]);
}

#[test]
fn two_bridges_with_the_same_kind_are_two_kinds() {
    let other = By::Module(Module {
        id: ModuleId::parse("live").unwrap(),
    });
    let mut stage = stage();
    stage.note_as(bridge(), vec![fact("voice", SPOKEN, true)]);
    stage.note_as(other.clone(), vec![fact("voice", "<live/>\n", false)]);
    stage.model([Line::says("好。"), Line::says("嗯。")]);
    stage.say("hi");
    stage.request_clear();
    stage.say("清空了");
    let k = stage.requests().len() - 1;
    assert_eq!(
        in_request(&stage, k, "voice"),
        [SPOKEN],
        "别的包同名不带 keep 的撤不掉它"
    );
}
