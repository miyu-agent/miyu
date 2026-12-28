//! 场景：熔断（`internal/blueprint/compaction.md` 第十条、第二条第 5 条，施工 6-6 上）。自动压缩连续失败 3 次、压完 3 个
//! 回合内又到线连着 3 次，写 `context.compaction_paused`；暂停着到线不压，放得下的照发，放不下的记一条没发出去的
//! `model.called`、这一轮出错结束。
//!
//! 压缩线 = 窗口 − 10 − 100（输出预留的上限 10、余量 100），暂停着放不放得下看窗口 − 10：中间留出 100 的一段，好让
//! 「过了线、放得下」测得到。替身的组装一条事件约五个 token，说完了的请求默认报 110。

use super::*;
use crate::event::{CallResult, CompactTrigger, CompactionPaused, PauseReason};
use crate::session::{Compaction, Pause};

/// 熔断的数照出厂的：3、3、3。
const PAUSE: Pause = Pause {
    failures: 3,
    turns: 3,
    refills: 3,
};

/// 压缩的数；`pause` 是熔断的数，没有的不熔断。
fn compaction(pause: Option<Pause>) -> Compaction {
    Compaction {
        reserve_cap: 10,
        margin: 100,
        line_percent: 100,
        margin_percent: 100,
        tail: 0,
        lead: 0,
        price: crate::estimate::Flat {
            image: 50,
            file: 50,
        },
        rebuild: None,
        pause,
        shorten: None,
        outline: None,
        isolate: false,
    }
}

/// 一个会压缩、会熔断的替身。
fn breaking(pause: Option<Pause>) -> Stage {
    let make = move || {
        let mut policy = policy();
        policy.compaction = Some(compaction(pause));
        policy
    };
    Stage::new(make, environment("~/src/miyu"), at(0))
}

/// 交限额，压缩线正好是 `line`：窗口 = 线 + 预留 10 + 余量 100。
fn line(stage: &mut Stage, line: u64) {
    stage.limits(Some(line + 110), None);
}

/// 线高到不会压。
fn no_line(stage: &mut Stage) {
    stage.limits(Some(1_000_000), None);
}

/// 第一轮说一句就完（报 110，有了锚），再交压缩线 100：第二轮一开头就过线。
fn one_turn_then_line(stage: &mut Stage) {
    stage.model([Line::says("好。")]);
    stage.say("hi");
    line(stage, 100);
}

/// 一轮到线，摘要请求出了不再来的错：一次压缩失败。
fn failed_compaction(stage: &mut Stage, words: &str) {
    stage.model([Line::fails(ErrorClass::Auth, "denied")]);
    stage.say(words);
}

/// 第 `from` 条以后的日志，一条一行。
fn since(stage: &Stage, from: usize) -> Vec<String> {
    stage.log()[from..].iter().map(told).collect()
}

/// 日志里的暂停，照先后。
fn pauses(stage: &Stage) -> Vec<&CompactionPaused> {
    stage
        .log()
        .iter()
        .filter_map(|event| match &event.body {
            Body::CompactionPaused(paused) => Some(paused),
            _ => None,
        })
        .collect()
}

/// 日志里每次压缩的 `refills`，照先后。
fn refills(stage: &Stage) -> Vec<Option<u32>> {
    stage
        .log()
        .iter()
        .filter_map(|event| match &event.body {
            Body::ContextCompacted(compacted) => Some(compacted.refills),
            _ => None,
        })
        .collect()
}

/// 发过几次摘要请求。
fn summaries(stage: &Stage) -> usize {
    stage
        .model_calls()
        .iter()
        .filter(|called| called.compaction.is_some())
        .count()
}

#[test]
fn the_third_failed_compaction_in_a_row_pauses_before_the_turn_ends() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    failed_compaction(&mut stage, "a");
    failed_compaction(&mut stage, "b");
    assert!(pauses(&stage).is_empty(), "两次还不停");
    let from = stage.log().len();
    failed_compaction(&mut stage, "c");
    let turn = from + 2;
    assert_eq!(
        since(&stage, from),
        [
            format!("{} message.user person", from + 1),
            format!("{turn} turn.started kernel t{turn}"),
            format!("{} model.called:error kernel t{turn}", from + 3),
            format!("{} context.compaction_paused kernel t{turn}", from + 4),
            format!("{} turn.ended:error kernel t{turn}", from + 5),
        ]
    );
    assert_eq!(
        pauses(&stage),
        [&CompactionPaused {
            reason: PauseReason::Failures,
            failures: Some(3),
            entry: None,
        }]
    );
    // 每次摘要请求的记录都写着是自动压缩的。
    let failed: Vec<_> = stage
        .model_calls()
        .into_iter()
        .filter(|called| called.result == CallResult::Error)
        .map(|called| called.compaction.clone())
        .collect();
    assert_eq!(failed, vec![Some(CompactTrigger::Auto); 3]);
}

#[test]
fn while_paused_a_request_that_fits_goes_out_without_compacting() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    let asked = stage.requests().len();
    stage.model([Line::says("好。")]);
    stage.say("d");
    assert_eq!(summaries(&stage), 3, "暂停着不再压");
    assert_eq!(stage.requests().len(), asked + 1, "过了线、放得下，照发");
    assert_eq!(
        story(&stage).last().map(String::as_str),
        Some(
            format!(
                "{} turn.ended:completed kernel t{}",
                stage.log().len(),
                stage.log().len() - 3
            )
            .as_str()
        )
    );
}

/// 暂停着放不下了，照样压、照样答（施工 CT-6，2026-12-29 项目主人定：压缩不停住）。以前不压也不发，这一轮出错结束。
#[test]
fn while_paused_a_request_that_cannot_fit_is_compacted_and_answered() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    // 放得下的这一轮报 300：窗口 210，下一轮用量加预留一定超。
    stage.model([Line::says("好。").reports(300)]);
    stage.say("d");
    compacting_turn(&mut stage, "e");
    assert_eq!(summaries(&stage), 4, "放不下了，又压");
    assert_eq!(stage.model_calls().last().unwrap().result, CallResult::Ok);
    assert_eq!(pauses(&stage).len(), 1);
}

/// 暂停着、放不下、又没压成的：这一轮出错结束，不再写一次暂停；下一轮照样再试。
#[test]
fn while_paused_another_failure_does_not_pause_again() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    stage.model([Line::says("好。").reports(300)]);
    stage.say("d");
    failed_compaction(&mut stage, "e");
    failed_compaction(&mut stage, "f");
    assert_eq!(summaries(&stage), 5);
    assert_eq!(pauses(&stage).len(), 1);
}

/// 暂停着（连续失败 3 次），下一轮报 `report`，再下一轮压没压，和那一次主请求的用量。
fn paused_then(report: u64) -> (bool, u64) {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    stage.model([Line::says("好。").reports(report)]);
    stage.say("d");
    stage.model([Line::says("好。"), Line::says("好。")]);
    stage.say("e");
    let used = stage.requests().last().unwrap().1.used.unwrap();
    (summaries(&stage) > 3, used)
}

#[test]
fn a_request_that_just_fits_the_window_still_goes_out() {
    // 用量是锚（报的）加锚以后新加的：先报一个一定放得下的，量出新加的有多少。
    let (compacted, used) = paused_then(150);
    assert!(!compacted);
    let added = used - 150;
    // 用量加预留 10 正好是窗口 210：放得下，照发；多一个就先压。
    assert_eq!(paused_then(200 - added), (false, 200));
    assert!(paused_then(201 - added).0);
}

#[test]
fn a_successful_compaction_starts_the_count_again() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    failed_compaction(&mut stage, "a");
    failed_compaction(&mut stage, "b");
    stage.model([Line::says("S1"), Line::says("好。")]);
    stage.say("c");
    failed_compaction(&mut stage, "d");
    failed_compaction(&mut stage, "e");
    // 那两轮她没真看到的话留在了尾巴里，失败也跟着在检查点后面，照样不算：只看写在压缩那一条前面还是后面。
    assert!(pauses(&stage).is_empty(), "压成了一次，前面的两次不算");
    failed_compaction(&mut stage, "f");
    assert_eq!(pauses(&stage).len(), 1);
}

/// 换了模型（施工 8-10，`compaction.md` 第十条第 6 条）：暂停解除，到线照常压；换过去以后再失败，从 0 数。照日志算：载入以后
/// 一样，撤掉换模型那一轮的也不回来。
#[test]
fn a_new_model_lifts_the_pause_and_failures_count_from_zero() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    assert_eq!(pauses(&stage).len(), 1);
    stage.configure("b/n");
    stage.crash();
    failed_compaction(&mut stage, "d");
    assert_eq!(summaries(&stage), 4, "换了模型，暂停解除：到线又压");
    failed_compaction(&mut stage, "e");
    assert_eq!(pauses(&stage).len(), 1, "换过去以后才两次");
    failed_compaction(&mut stage, "f");
    assert_eq!(pauses(&stage).len(), 2, "第三次又暂停");
    // 换成一样的不记，也就不解除：放不下了照样压，没压成也不再写一次。
    stage.configure("b/n");
    failed_compaction(&mut stage, "g");
    assert_eq!(pauses(&stage).len(), 2, "还暂停着");
}

#[test]
fn only_failed_automatic_compactions_that_end_the_turn_count() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    failed_compaction(&mut stage, "a");
    // 摘要请求出了能再来的错，再来一次成了不再来的错：一轮只算一次。
    stage.model([
        Line::fails(ErrorClass::Retryable, "busy"),
        Line::fails(ErrorClass::Auth, "denied"),
    ]);
    stage.say("b");
    // 摘要请求被打断：不算。
    stage.model([Line::says("S").held()]);
    stage.say("c");
    stage.interrupt(Queued::Send);
    // 摘要请求出了能再来的错，等着再来时被打断：最后一条是出错的摘要请求，可这一轮不是出错结束的，不算。
    stage.hold_wakes();
    stage.model([Line::fails(ErrorClass::Retryable, "busy")]);
    stage.say("c2");
    stage.interrupt(Queued::Send);
    stage.unhold_wakes();
    // 没到线，主请求出错：不算。
    no_line(&mut stage);
    stage.model([Line::fails(ErrorClass::Auth, "denied")]);
    stage.say("d");
    line(&mut stage, 100);
    assert!(pauses(&stage).is_empty(), "只算了两次");
    failed_compaction(&mut stage, "e");
    assert_eq!(
        pauses(&stage),
        [&CompactionPaused {
            reason: PauseReason::Failures,
            failures: Some(3),
            entry: None,
        }]
    );
}

#[test]
fn without_the_numbers_in_the_snapshot_nothing_pauses() {
    let mut stage = breaking(None);
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c", "d"] {
        failed_compaction(&mut stage, words);
    }
    assert!(pauses(&stage).is_empty());
    assert_eq!(summaries(&stage), 4, "照旧每轮都压");
}

#[test]
fn undoing_the_turn_that_paused_resumes_automatic_compaction() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    let paused_turn = *stage.turns().last().unwrap();
    stage.revert(paused_turn);
    stage.model([Line::says("S1"), Line::says("好。")]);
    stage.say("d");
    assert_eq!(summaries(&stage), 4, "撤掉了暂停，又压了");
}

#[test]
fn after_a_restart_it_is_still_paused() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    stage.restart();
    line(&mut stage, 100);
    stage.model([Line::says("好。")]);
    stage.say("d");
    assert_eq!(summaries(&stage), 3, "载入以后照日志算，还暂停着");
}

/// 一轮到线压一次，压完照常答。
fn compacting_turn(stage: &mut Stage, words: &str) {
    stage.model([Line::says("S"), Line::says("好。")]);
    stage.say(words);
}

/// 连着三次压完都没腾出地方的：还放得下的先不压（每一步都压只是白断缓存），放不下了照样压（施工 CT-6）。
#[test]
fn after_three_compactions_that_made_no_room_it_waits_until_the_request_cannot_fit() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    compacting_turn(&mut stage, "a");
    compacting_turn(&mut stage, "b");
    compacting_turn(&mut stage, "c");
    assert_eq!(refills(&stage), [None, Some(1), Some(2)]);
    stage.model([Line::says("好。").reports(300)]);
    stage.say("d");
    assert_eq!(refills(&stage).len(), 3, "过了线、放得下，照发");
    compacting_turn(&mut stage, "e");
    assert_eq!(refills(&stage), [None, Some(1), Some(2), Some(3)]);
    assert_eq!(stage.model_calls().last().unwrap().result, CallResult::Ok);
    assert!(pauses(&stage).is_empty(), "不写暂停");
}

#[test]
fn the_third_turn_after_a_compaction_is_still_quick_and_the_fourth_is_not() {
    for (quiet, expected) in [(1, Some(1)), (2, None)] {
        let mut stage = breaking(Some(PAUSE));
        one_turn_then_line(&mut stage);
        compacting_turn(&mut stage, "a");
        // 中间几轮线高，不压；最后一轮再到线。
        no_line(&mut stage);
        for k in 0..quiet {
            stage.model([Line::says("好。")]);
            stage.say(&format!("quiet {k}"));
        }
        line(&mut stage, 100);
        compacting_turn(&mut stage, "b");
        assert_eq!(refills(&stage), [None, expected], "中间隔了 {quiet} 轮");
    }
}

mod room;
