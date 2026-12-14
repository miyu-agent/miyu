//! 自动压缩的开关（施工 AC-1）：关着时不自动压、不重发，手动压缩照常。

use super::manual::{after_one_turn, manual};
use super::overflow::{overflowing, too_long};
use super::prepare::{compactions, two_turns, words};
use super::prepare_drop::prepared_calls;
use super::prepare_line::capped;
use super::*;
use crate::event::TransientBody;

/// 推给头的压缩那几样一共几条。
fn pushed(stage: &Stage) -> usize {
    stage
        .transients()
        .iter()
        .filter(|transient| {
            matches!(
                transient.body,
                TransientBody::CompactionStarted(_)
                    | TransientBody::CompactionProgress(_)
                    | TransientBody::CompactionDone(_)
            )
        })
        .count()
}

#[test]
fn with_it_off_the_line_is_not_reported_and_nothing_is_compacted() {
    let mut stage = capped();
    stage.auto_compaction(false);
    stage.prepare_model([Line::says("P1")]);
    two_turns(&mut stage, 330, 390);
    // 第二轮的请求 345：开着的话过了起压线 340，关着不发摘要请求。
    assert!(stage.prepares().is_empty(), "不提前压");
    // 第三轮的请求 405：开着的话到线 400 换上，关着照发。
    stage.model([Line::says("好")]);
    stage.say(&words(10));
    assert_eq!(stage.requests().len(), 3, "三轮各一次主请求");
    assert!(compactions(&stage).is_empty(), "一个字节都不改");
    assert_eq!(pushed(&stage), 0, "不推压缩的瞬时事件");
    let limits = stage.context_limits();
    assert_eq!(
        (limits.window, limits.compaction_line),
        (Some(500), None),
        "不报压缩线，头也就不画线"
    );
}

#[test]
fn a_request_the_provider_calls_too_long_ends_without_compacting() {
    let mut stage = overflowing();
    stage.auto_compaction(false);
    stage.limits(Some(1_000_000), None);
    stage.model([Line::says("好。")]);
    stage.say("hi");
    let asked = stage.requests().len();
    stage.model([too_long()]);
    stage.say("再说");
    assert_eq!(stage.requests().len(), asked + 1, "不压、也不重发");
    assert!(compactions(&stage).is_empty());
    assert!(
        story(&stage)
            .last()
            .is_some_and(|line| line.contains("turn.ended:error")),
        "如实报错结束这一轮"
    );
}

#[test]
fn asked_to_compact_she_still_does_it_with_it_off() {
    let mut stage = manual(None);
    stage.auto_compaction(false);
    after_one_turn(&mut stage);
    stage.model([Line::says("S1")]);
    let asked = stage.request_compaction(None);
    let compacted = compactions(&stage);
    assert_eq!(compacted.len(), 1, "手动压缩照常");
    assert_eq!(
        compacted[0].trigger,
        Some(crate::event::CompactTrigger::Manual)
    );
    assert!(
        matches!(stage.outcome(&asked), Some(Outcome::Accepted { .. })),
        "收下了"
    );
}

#[test]
fn changing_the_persona_is_recorded_without_compacting() {
    let mut stage = manual(None);
    after_one_turn(&mut stage);
    // 上一轮开着。换人格时要用刚改的设置，不能沿用上一轮。
    stage.auto_compaction(false);
    let asked = stage.recast(Some("miyu"));
    assert!(
        matches!(stage.outcome(&asked), Some(Outcome::Accepted { .. })),
        "收下了"
    );
    assert_eq!(stage.requests().len(), 1, "换人格不发摘要请求");
    assert!(compactions(&stage).is_empty(), "换人格不压");
    assert!(
        stage.log().iter().any(|event| matches!(
            &event.body,
            Body::PolicyChanged(changed) if changed.persona.as_deref() == Some("miyu")
        )),
        "人换的照记"
    );
}

#[test]
fn switching_off_discards_ready_and_late_summaries_without_retrying() {
    for (reply, held) in [
        (Line::says("旧摘要"), false),
        (Line::says("晚到的摘要").held(), true),
        (Line::calls("", &[("read", "{}")]).held(), true),
    ] {
        let mut stage = capped();
        stage.prepare_model([reply]);
        two_turns(&mut stage, 330, 390);
        assert_eq!(stage.prepares().len(), 1);
        stage.auto_compaction(false);
        stage.model([Line::says("好").reports(390)]);
        stage.say(&words(10));
        if held {
            stage.release_prepare();
        }
        let called = prepared_calls(&stage);
        assert_eq!(called.len(), 1, "发出的预压缩照常记账");
        assert!(called[0].usage.is_some());
        assert_eq!(stage.prepares().len(), 1, "不再发隔离式请求");
        assert!(compactions(&stage).is_empty());
        // 再打开也不能把关掉时丢弃的摘要换回来。
        stage.auto_compaction(true);
        stage.model([Line::says("继续")]);
        stage.say(&words(10));
        assert!(compactions(&stage).is_empty());
        assert_eq!(stage.prepares().len(), 2, "重新提前压");
    }
}
