//! 向上回报等子会话自己的后台命令（施工 BG-1，`internal/blueprint/kernel/session.md`「向上回报」第 2、4 条，`agents.md`
//! 第二条第 2 条）：一轮结束时它自己放到后台的命令还在跑，先不报；命令结束叫醒它开的那一轮结束时报那一轮的话；结束了
//! 不叫醒它的（她自己停的、撤销停的、载入补 `aborted` 的、重启停的），落了盘它闲着就报最近结束的那一轮的话。

use super::upward::{child, last_turn, up};
use super::*;
use crate::event::{ChildReason, JobReason, JobReported};

/// 交代那一轮（3 号）放一条后台命令 `j1` 到后台，说完了：这时不报。
fn started_one() -> Stage {
    let mut s = child();
    s.model([
        Line::calls("放到后台。", &[("shell", "{}")]),
        Line::says("测试在跑。"),
    ]);
    s.tools([Play::starts_command(1, "跑测试")]);
    s.say("跑测试，说过没过");
    assert!(
        s.reported_up().is_empty(),
        "自己的后台命令还在跑：{:#?}",
        story(&s)
    );
    s
}

/// 起 `j1` 的那次调用和那一轮的命令编号：命令自己结束时，回报的 `by`、`cause` 照它们。
fn starter(s: &Stage) -> (By, Option<CommandId>) {
    let started = s
        .log()
        .iter()
        .find(|event| matches!(event.body, Body::ToolResult(_)))
        .expect("起命令的那次调用有结果");
    (started.by.clone(), started.cause.clone())
}

/// 第一轮：3 号。
fn first() -> TurnId {
    TurnId::new(seq(3))
}

#[test]
fn the_turn_the_command_ending_wakes_reports_its_answer() {
    let mut s = started_one();
    s.model([Line::says("测试都过了。")]);
    let (by, cause) = starter(&s);
    s.job_ends(1, JobReason::Exited, by, cause);
    assert_eq!(
        s.reported_up(),
        [up(
            last_turn(&s),
            ChildReason::Done,
            "测试都过了。",
            false,
            false
        )],
        "报的是被叫醒的那一轮最后说的话：{:#?}",
        story(&s)
    );
    s.crash();
    assert_eq!(s.reported_up().len(), 2, "载入时照日志算出同一份，再交一次");
    assert_eq!(s.reported_up()[0], s.reported_up()[1]);
}

#[test]
fn a_turn_woken_while_the_command_still_runs_does_not_report() {
    let mut s = started_one();
    s.model([Line::says("还在跑。")]);
    let (by, cause) = starter(&s);
    s.job_lines(1, "running 12 tests\n", 1, by, cause);
    assert!(s.turns().len() > 1, "出的行叫醒了它");
    assert!(s.reported_up().is_empty(), "命令还在跑：{:#?}", story(&s));
}

#[test]
fn a_command_she_stops_herself_releases_the_report_at_once() {
    let mut s = started_one();
    let (by, cause) = starter(&s);
    let stopped = JobReported {
        job: crate::id::JobId::new(1).unwrap(),
        reason: JobReason::Stopped,
        exit_code: None,
        signal: None,
        by_model: true,
        duration_ms: Some(1_000),
        output: None,
        chars: None,
        tail: None,
    };
    s.job_ends_with(by, cause, stopped);
    assert_eq!(s.turns().len(), 1, "她自己停的不叫醒");
    assert_eq!(
        s.reported_up(),
        [up(first(), ChildReason::Done, "测试在跑。", false, false)],
        "闲着、命令都结束了：当场报最近那一轮的话"
    );
}

#[test]
fn a_command_stopped_by_undo_releases_the_report() {
    let mut s = started_one();
    let undo = s.revert(first());
    s.job_ends(1, JobReason::Undone, person(), Some(undo));
    assert_eq!(s.turns().len(), 1, "撤销停的不叫醒");
    assert_eq!(
        s.reported_up(),
        [up(first(), ChildReason::Done, "测试在跑。", false, false)]
    );
}

#[test]
fn a_command_aborted_on_load_releases_the_report() {
    let mut s = started_one();
    s.crash();
    assert_eq!(
        s.reported_up(),
        [up(first(), ChildReason::Done, "测试在跑。", false, false)],
        "载入补的 aborted 落了盘，报一次：{:#?}",
        story(&s)
    );
}

#[test]
fn a_command_stopped_by_a_restart_is_reported_on_load() {
    let mut s = started_one();
    s.restarting();
    s.job_ends(1, JobReason::Restarted, By::Kernel, None);
    assert!(s.reported_up().is_empty(), "要关了，不交");
    s.crash();
    assert_eq!(
        s.reported_up(),
        [up(first(), ChildReason::Done, "测试在跑。", false, false)],
        "再载入时照日志算出该报，交一次"
    );
}
