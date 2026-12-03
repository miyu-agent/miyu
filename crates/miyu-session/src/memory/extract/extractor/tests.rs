//! 一个会话的抽取状态（`Extractor`）：闹钟作废、在路上的只有一个、同一段失败三次才放过；一直不闲的会话该不该抽、不等闲的那一次新一轮开始不撤（施工 E-5）。

use super::*;
use crate::memory::extract::ended_only;
use crate::memory::extract::tests::seq;
use miyu_kernel::event::Body;
use miyu_kernel::id::TurnId;
use miyu_kernel::time::Timestamp;

/// 上一个闹钟：照 `actor/extract.rs` 那样起一个睡一小时的任务、交给它记下，交回任务。
fn alarm(extractor: &Extractor) -> tokio::task::JoinHandle<()> {
    let generation = extractor.arm();
    let task = tokio::spawn(tokio::time::sleep(std::time::Duration::from_secs(3600)));
    extractor.ring(generation, task.abort_handle());
    task
}

#[tokio::test]
async fn a_cancelled_alarm_stops_sleeping() {
    // 施工 IDLE-1：忙闲来回十次，睡着的闹钟只剩最后上的那一个；撤掉的、被新的顶掉的当场取消，不再睡满 `extract_idle`。
    let extractor = Extractor::default();
    let mut tasks = Vec::new();
    for _ in 0..10 {
        tasks.push(alarm(&extractor));
        extractor.cancel();
        tasks.push(alarm(&extractor));
    }
    tokio::task::yield_now().await;
    let (last, earlier) = tasks.split_last().expect("上过");
    for task in earlier {
        assert!(task.is_finished(), "撤掉的、顶掉的都取消了");
    }
    assert!(!last.is_finished(), "最后上的还睡着");
    // 作废了才记下的（又上了新的）当场取消。
    let stale = extractor.arm();
    let current = alarm(&extractor);
    let late = tokio::spawn(tokio::time::sleep(std::time::Duration::from_secs(3600)));
    extractor.ring(stale, late.abort_handle());
    tokio::task::yield_now().await;
    assert!(late.is_finished(), "作废的不留");
    assert!(!current.is_finished());
    // 会话退下了（抽取状态放下）：睡着的也取消。
    drop(extractor);
    tokio::task::yield_now().await;
    assert!(current.is_finished(), "放下时取消");
    assert!(last.is_finished(), "被顶掉的早取消了");
}

#[test]
fn an_alarm_is_void_once_another_is_set_or_a_turn_starts() {
    let extractor = Extractor::default();
    let first = extractor.arm();
    assert!(extractor.due(first));
    let second = extractor.arm();
    assert!(!extractor.due(first), "上了新的，旧的作废");
    extractor.cancel();
    assert!(!extractor.due(second), "忙起来了");
    let third = extractor.arm();
    assert!(extractor.start(third));
    assert!(!extractor.due(third), "在路上的只有一个");
    assert!(!extractor.start(third));
    assert_eq!(extractor.finish(seq(1), true), 0);
    assert!(extractor.due(third));
    extractor.start(third);
    extractor.abandon();
    assert!(extractor.due(third), "读不成的放下，不算失败");
}

#[test]
fn the_same_slice_failing_three_times_is_let_go() {
    let extractor = Extractor::default();
    let failed = |after: u64| {
        let generation = extractor.arm();
        assert!(extractor.start(generation));
        extractor.finish(seq(after), false)
    };
    assert_eq!(failed(5), 1);
    assert_eq!(failed(5), 2);
    assert_eq!(failed(9), 1, "换了一段重新数");
    assert_eq!(failed(9), 2);
    assert_eq!(failed(9), 3);
    assert_eq!(failed(9), 1, "放过以后重新数");
}

#[test]
fn an_alarm_is_pending_until_it_starts_or_is_let_go() {
    let extractor = Extractor::default();
    assert!(!extractor.pending(), "没上过闹钟");
    let first = extractor.arm();
    assert!(extractor.pending(), "上了，还没响");
    extractor.disarm(first);
    assert!(!extractor.pending(), "响了、不抽，放下了");
    let second = extractor.arm();
    extractor.disarm(first);
    assert!(extractor.pending(), "作废的那一个放下不算数");
    assert!(extractor.start(second));
    assert!(extractor.pending(), "在路上");
    extractor.finish(seq(1), true);
    assert!(!extractor.pending(), "抽完了");
    extractor.arm();
    extractor.cancel();
    assert!(!extractor.pending(), "忙起来撤掉了");
    let third = extractor.arm();
    extractor.start(third);
    extractor.abandon();
    assert!(!extractor.pending(), "读不成的放下了");
}

/// 一直不闲的会话（施工 E-5）：结束了几轮照落了盘的 `turn.ended` 数，满 `max_turns` 轮或者最早那一轮等满 `max_wait` 才该抽；
/// 开始抽一次清零；有一次在路上、已经有一次在等着的不算该抽。
#[test]
fn a_busy_session_is_overdue_after_enough_turns_or_enough_waiting() {
    let hour = std::time::Duration::from_secs(3600);
    let now = |at: &str| Timestamp::parse(at).expect("合写法");
    let extractor = Extractor::default();
    assert!(
        !extractor.overdue(now("2026-10-27T09:00:00.000Z"), 2, hour),
        "一轮都没结束"
    );
    extractor.note_ended(1, now("2026-10-27T08:00:00.000Z"));
    assert!(
        !extractor.overdue(now("2026-10-27T08:59:59.999Z"), 3, hour),
        "一轮、差一毫秒满一小时"
    );
    assert!(
        extractor.overdue(now("2026-10-27T09:00:00.000Z"), 3, hour),
        "最早那一轮正好等满一小时"
    );
    extractor.note_ended(2, now("2026-10-27T08:20:00.000Z"));
    assert!(
        extractor.overdue(now("2026-10-27T08:20:00.000Z"), 3, hour),
        "正好三轮"
    );
    assert!(
        !extractor.overdue(now("2026-10-27T08:20:00.000Z"), 4, hour),
        "三轮不够四轮"
    );
    // 开始抽清零：最早那一轮从下一轮算起。
    let generation = extractor.arm();
    assert!(extractor.start(generation));
    assert!(
        !extractor.overdue(now("2026-10-27T12:00:00.000Z"), 1, hour),
        "在路上"
    );
    extractor.finish(seq(12), true);
    assert!(
        !extractor.overdue(now("2026-10-27T12:00:00.000Z"), 1, hour),
        "清零了"
    );
    extractor.note_ended(1, now("2026-10-27T11:30:00.000Z"));
    assert!(
        !extractor.overdue(now("2026-10-27T12:00:00.000Z"), 2, hour),
        "从这一轮算起才半小时"
    );
    assert!(extractor.overdue(now("2026-10-27T12:30:00.000Z"), 2, hour));
}

/// 最早那一轮从它那一批落盘的时刻起算（施工 FL-2）：没有结束的轮的那一批落了盘不算，不提前开始等。
#[test]
fn the_wait_starts_when_a_batch_with_an_ended_turn_lands() {
    let hour = std::time::Duration::from_secs(3600);
    let at = |text: &str| Timestamp::parse(text).expect("合写法");
    let extractor = Extractor::default();
    extractor.note_ended(0, at("2026-10-27T08:00:00.000Z"));
    extractor.note_ended(1, at("2026-10-27T09:30:00.000Z"));
    assert!(
        !extractor.overdue(at("2026-10-27T10:00:00.000Z"), 3, hour),
        "从九点半落盘那一批起算，才半小时"
    );
    assert!(extractor.overdue(at("2026-10-27T10:30:00.000Z"), 3, hour));
    // 后面又落了一轮：还是从最早那一轮起算。
    extractor.note_ended(1, at("2026-10-27T10:20:00.000Z"));
    assert!(
        extractor.overdue(at("2026-10-27T10:30:00.000Z"), 3, hour),
        "照最早那一轮，不照最新那一轮"
    );
}

/// 不等闲的那一次（施工 E-5）：新一轮开始撤闹钟不撤它，读回来照样开得成，不会让一直不闲的会话永远抽不成；在路上的只有一个。
#[test]
fn a_forced_extraction_survives_a_new_turn() {
    let extractor = Extractor::default();
    extractor.note_ended(
        1,
        Timestamp::parse("2026-10-27T08:00:00.000Z").expect("合写法"),
    );
    assert!(extractor.force());
    assert!(extractor.pending(), "等着的也不退下");
    assert!(!extractor.force(), "已经有一次在等着");
    assert!(
        !extractor.overdue(
            Timestamp::parse("2026-10-27T10:00:00.000Z").expect("合写法"),
            1,
            std::time::Duration::ZERO
        ),
        "等着的不再算该抽"
    );
    extractor.cancel();
    extractor.arm();
    extractor.cancel();
    assert!(extractor.start_forced(), "读的时候来了新一轮，照样开");
    assert!(!extractor.start_forced(), "一次只开一回");
    assert!(!extractor.force(), "在路上的不再上");
    extractor.finish(seq(4), true);
    assert!(!extractor.pending());
    assert!(
        !extractor.overdue(
            Timestamp::parse("2026-10-27T10:00:00.000Z").expect("合写法"),
            1,
            std::time::Duration::ZERO
        ),
        "开始抽清零了"
    );
    // 闲下来的闹钟先开了：不等闲的那一次开不成，放下。
    assert!(extractor.force());
    let generation = extractor.arm();
    assert!(extractor.start(generation));
    assert!(!extractor.start_forced());
    assert!(extractor.pending(), "闲下来的那一次还在路上");
    extractor.finish(seq(8), true);
    assert!(!extractor.pending(), "不等闲的那一次也放下了");
    // 读不成的放下：不留在等着。
    assert!(extractor.force());
    extractor.unforce();
    assert!(!extractor.pending());
}

/// 一条 `turn.ended`：第 `n` 条，在 `at` 那一刻。
fn ended(n: u64, at: &str) -> Event {
    Event {
        seq: seq(n),
        at: Timestamp::parse(at).expect("合写法"),
        turn: Some(TurnId::new(seq(n - 1))),
        by: miyu_kernel::origin::By::Kernel,
        cause: None,
        body: Body::TurnEnded(miyu_kernel::event::TurnEnded {
            reason: miyu_kernel::event::EndReason::Completed,
        }),
    }
}

/// 不等闲的那一次只取到最后一条 `turn.ended`（施工 E-5）：以后的（正在跑的那一轮、还没开始的人话）不要；一轮都没结束的
/// 什么都不留。
#[test]
fn a_forced_read_stops_at_the_last_ended_turn() {
    let mut events = vec![
        ended(4, "2026-10-27T08:00:00.000Z"),
        ended(8, "2026-10-27T08:01:00.000Z"),
        ended(12, "2026-10-27T08:02:00.000Z"),
    ];
    events[2].body = Body::TurnStarted(Box::new(miyu_kernel::event::TurnStarted {
        trigger: None,
        triggers: Vec::new(),
        cwd: None,
        dirs: Vec::new(),
        tail: None,
    }));
    ended_only(&mut events);
    assert_eq!(
        events.iter().map(|event| event.seq).collect::<Vec<_>>(),
        [seq(4), seq(8)]
    );
    let mut none = vec![ended(4, "2026-10-27T08:00:00.000Z")];
    none[0].body = Body::TurnStarted(Box::new(miyu_kernel::event::TurnStarted {
        trigger: None,
        triggers: Vec::new(),
        cwd: None,
        dirs: Vec::new(),
        tail: None,
    }));
    ended_only(&mut none);
    assert!(none.is_empty());
}

/// 连着失败（施工 E-5 补）：不等闲的那一路每失败一次要攒的轮数翻一倍，等满的时间照旧；成了一次复位。
#[test]
fn failing_doubles_the_turns_a_busy_session_waits_for() {
    let hour = std::time::Duration::from_secs(3600);
    let at = |text: &str| Timestamp::parse(text).expect("合写法");
    let extractor = Extractor::default();
    let turns = |n: usize| extractor.note_ended(n, at("2026-10-27T08:00:00.000Z"));
    let fail = || {
        assert!(extractor.force() && extractor.start_forced());
        extractor.finish(seq(1), false);
    };
    let early = at("2026-10-27T08:10:00.000Z");
    turns(3);
    assert!(extractor.overdue(early, 3, hour), "头一次攒满三轮");
    fail();
    turns(5);
    assert!(!extractor.overdue(early, 3, hour), "失败一次：要六轮");
    turns(1);
    assert!(extractor.overdue(early, 3, hour));
    fail();
    turns(11);
    assert!(!extractor.overdue(early, 3, hour), "失败两次：要十二轮");
    assert!(
        extractor.overdue(at("2026-10-27T09:00:00.000Z"), 3, hour),
        "等满的时间不翻倍"
    );
    turns(1);
    assert!(extractor.overdue(early, 3, hour));
    assert!(extractor.force() && extractor.start_forced());
    extractor.finish(seq(1), true);
    turns(3);
    assert!(extractor.overdue(early, 3, hour), "成了一次复位：又是三轮");
}
