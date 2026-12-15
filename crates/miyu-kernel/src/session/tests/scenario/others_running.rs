//! 子代理的回报记下那一刻还有谁在跑（施工 SA-1，#91，`internal/blueprint/kernel/session.md`「回报」第 4 条）：父会话的内核
//! 记 `child.reported` 时填 `running`，照账本的还在跑的任务取子代理，不含报的这一个；停掉的、报完的不算，后台命令不算，
//! 派它的那一轮撤掉了的不算，别的会话、孙代理的回报对不上账本、根本记不进来。快照里没有那几份字的不记。

use super::reports::CHILD;
use super::*;
use crate::event::ChildReason;
use crate::id::JobId;

/// 别的两个子代理的会话。
const SECOND: &str = "01a0d78c-ca52-7d19-8b64-000000000002";
const THIRD: &str = "01a0d78c-ca52-7d19-8b64-000000000003";

/// 快照里有写还在跑的那几份字的策略。
fn telling() -> Policy {
    let mut policy = policy();
    policy.reports.others = true;
    policy
}

/// 第一轮派出去三个子代理 `j1`、`j2`、`j3` 和一个后台命令 `j4`，说完了；每份回报都由她回一句。
fn three(policy: fn() -> Policy) -> Stage {
    let mut s = Stage::new(policy, environment("~/src/miyu"), at(0));
    s.model([
        Line::calls(
            "派出去。",
            &[
                ("shell", "{}"),
                ("shell", "{}"),
                ("shell", "{}"),
                ("shell", "{}"),
            ],
        ),
        Line::says("派出去了。"),
    ]);
    s.tools([
        Play::starts_agent(1, "查 CI", CHILD),
        Play::starts_agent(2, "看日志", SECOND),
        Play::starts_agent(3, "改文档", THIRD),
        Play::starts_command(4, "跑测试"),
    ]);
    s.say("分头去做");
    s
}

/// 日志里最后一条 `child.reported` 记下的还在跑的，照编号写成 `j<n>`；没记的是 `None`。
fn last_running(s: &Stage) -> Option<Vec<String>> {
    let reported = s
        .log()
        .iter()
        .rev()
        .find_map(|event| match &event.body {
            Body::ChildReported(reported) => Some(reported.as_ref()),
            _ => None,
        })
        .expect("记下了回报");
    reported
        .running
        .as_ref()
        .map(|running| running.iter().map(JobId::to_string).collect())
}

/// 三个子代理先后报：第一份写另外两个，第二份写还剩的那一个，最后一份写空的；后台命令一直在跑，也不算。
#[test]
fn each_report_records_the_other_subagents_still_running() {
    let mut s = three(telling);
    s.model([Line::says("j2 回来了。")]);
    s.child_reports(2, SECOND, ChildReason::Done, "日志看完了。");
    assert_eq!(last_running(&s), Some(vec!["j1".into(), "j3".into()]));
    s.model([Line::says("j1 回来了。")]);
    s.child_reports(1, CHILD, ChildReason::Done, "CI 红在 macOS。");
    assert_eq!(last_running(&s), Some(vec!["j3".into()]));
    s.model([Line::says("都回来了。")]);
    s.child_reports(3, THIRD, ChildReason::Done, "文档改好了。");
    assert_eq!(
        last_running(&s),
        Some(Vec::new()),
        "后台命令 j4 还在跑，不算"
    );
}

/// 停掉的（人停的、她自己停的）、报过的不算在跑；出错结束的照样是报完了。
#[test]
fn stopped_and_finished_subagents_are_not_running() {
    let mut s = three(telling);
    s.model([Line::says("j1 被停了。")]);
    s.child_stopped(1, CHILD, false);
    assert_eq!(last_running(&s), Some(vec!["j2".into(), "j3".into()]));
    s.child_stopped(2, SECOND, true);
    assert_eq!(last_running(&s), Some(vec!["j3".into()]), "停掉的 j1 不算");
    s.model([Line::says("j3 出错了。")]);
    s.child_reports(3, THIRD, ChildReason::Done, "出错了：权限不够。");
    assert_eq!(last_running(&s), Some(Vec::new()));
}

/// 别的会话、孙代理的回报对不上这个会话的账本，记不进来；之后这个会话自己的回报照样只列自己的子代理。
#[test]
fn reports_of_other_sessions_are_refused_and_never_listed() {
    let mut s = three(telling);
    let before = s.log().len();
    // 孙代理的子会话交来的：编号不是这个会话派的（真的孙代理是 `j1.1` 这种，交给 j1 的子会话；替身只造得出一段的编号）。
    s.child_reports(
        11,
        "01a0d78c-ca52-7d19-8b64-000000000011",
        ChildReason::Done,
        "孙代理做完了。",
    );
    assert_eq!(s.log().len(), before, "孙代理的回报不进父会话");
    s.model([Line::says("j1 回来了。")]);
    s.child_reports(1, CHILD, ChildReason::Done, "做完了。");
    assert_eq!(last_running(&s), Some(vec!["j2".into(), "j3".into()]));
}

/// 派它的那一轮撤掉了的（停它的回报还没到）不算：她看不到派它的那次调用。
#[test]
fn a_subagent_from_an_undone_turn_is_not_listed() {
    let mut s = three(telling);
    s.model([
        Line::calls("再派一个。", &[("shell", "{}")]),
        Line::says("派了。"),
    ]);
    s.tools([Play::starts_agent(
        5,
        "补测试",
        "01a0d78c-ca52-7d19-8b64-000000000005",
    )]);
    s.say("再派一个补测试");
    let second = s.turns()[1];
    s.revert(second);
    s.model([Line::says("好的。"), Line::says("j1 回来了。")]);
    s.say("先不补了");
    s.child_reports(1, CHILD, ChildReason::Done, "做完了。");
    assert_eq!(last_running(&s), Some(vec!["j2".into(), "j3".into()]));
}

/// 快照里没有那几份字的（以前造的）：不记，日志里的这一条和原来一样。
#[test]
fn an_old_snapshot_records_nothing() {
    let mut s = three(policy);
    s.model([Line::says("j2 回来了。")]);
    s.child_reports(2, SECOND, ChildReason::Done, "日志看完了。");
    assert_eq!(last_running(&s), None);
    let line = s.log().last().map(Event::to_line);
    assert!(
        s.log()
            .iter()
            .filter(|event| event.body.kind() == "child.reported")
            .all(|event| !event.to_line().contains("running")),
        "{line:?}"
    );
}
