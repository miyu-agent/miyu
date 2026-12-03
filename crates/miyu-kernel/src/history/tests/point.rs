//! 撤到最近一句（施工 UN-2，`history/point.rs`）：边界落在哪一条、跟着撤哪几句。工具跑着时说的、她正出字时说的、一次请求
//! 一起带上的两句、别的会话的话不当边界、听到它的压缩跟着撤、没人听到的不当边界、只有开轮的话时撤整轮；撤一截以后有效历史
//! 只少那一截，账本照样查得过，恢复放回。

use super::*;
use crate::event::Span;
use crate::id::TurnId;

/// 回合 `turn` 里人说的一句。
fn person(seq: u64, turn: u64) -> Event {
    event(seq, Some(turn), ALICE, "message.user", r#"{"blocks":[]}"#)
}

/// 回合 `turn` 里的一次请求的记录，看到了第 `seen` 条为止。
fn called(seq: u64, turn: u64, seen: u64) -> Event {
    let body = format!(r#"{{"seen":{seen},"messages":1,"result":"ok"}}"#);
    event(seq, Some(turn), KERNEL, "model.called", &body)
}

/// 回合 `turn` 里一条回复：`n` 个调用，请求看到了第 `seen` 条为止。
fn reply(seq: u64, turn: u64, seen: u64, n: u32) -> Event {
    event(
        seq,
        Some(turn),
        MODEL,
        "message.assistant",
        &calls(seq, seen, n),
    )
}

fn ended(seq: u64, turn: u64) -> Event {
    event(
        seq,
        Some(turn),
        KERNEL,
        "turn.ended",
        r#"{"reason":"completed"}"#,
    )
}

/// 人说一句（2）开一轮（3），她调工具（4、5）；工具跑着时人又说一句（6），结果（7）回来以后的请求听到了它（8、9），收尾（10）。
fn said_while_the_tool_ran() -> Vec<Event> {
    let body = r#"{"trigger":2}"#;
    vec![
        created(),
        message(2, ALICE),
        event(3, Some(3), KERNEL, "turn.started", body),
        reply(4, 3, 3, 1),
        called(5, 3, 3),
        person(6, 3),
        result(7, 3, "call_4_1"),
        reply(8, 3, 7, 0),
        called(9, 3, 7),
        ended(10, 3),
    ]
}

fn turn3() -> TurnId {
    TurnId::new(Seq::new(3).unwrap())
}

fn point(history: &History) -> Option<(u64, Vec<u64>)> {
    history.point(turn3()).map(|point| {
        (
            point.from.get(),
            point.messages.iter().map(|m| m.get()).collect(),
        )
    })
}

#[test]
fn words_said_while_a_tool_ran_are_cut_from_the_reply_that_heard_them() {
    let history = feed(said_while_the_tool_ran());
    assert_eq!(
        point(&history),
        Some((8, vec![6])),
        "结果 7 答的是留着的回复里的调用"
    );
}

#[test]
fn undoing_the_cut_keeps_the_rest_and_a_restore_puts_it_back() {
    let mut events = said_while_the_tool_ran();
    events.push(event(
        11,
        None,
        ALICE,
        "turn.reverted",
        r#"{"turns":[3],"from":8,"messages":[6]}"#,
    ));
    let history = feed(events.clone());
    assert_eq!(seqs(&history), vec![1, 2, 3, 4, 5, 7]);
    events.push(event(
        12,
        None,
        ALICE,
        "turn.unreverted",
        r#"{"turns":[3],"from":8,"messages":[6]}"#,
    ));
    events.push(reverted(13, &[3]));
    let history = feed(events);
    assert_eq!(seqs(&history), vec![1], "恢复以后再撤整轮：一轮都不剩");
    assert_eq!(point(&history), None);
}

#[test]
fn words_said_while_she_was_writing_keep_that_reply() {
    // 她正出字时（请求看到 3）人说了 4；这次回复 5 留着、调用的结果 7 留着，下一次请求（8）听到了 4。
    let body = r#"{"trigger":2}"#;
    let history = feed([
        created(),
        message(2, ALICE),
        event(3, Some(3), KERNEL, "turn.started", body),
        person(4, 3),
        reply(5, 3, 3, 1),
        called(6, 3, 3),
        result(7, 3, "call_5_1"),
        reply(8, 3, 7, 0),
        called(9, 3, 7),
        ended(10, 3),
    ]);
    assert_eq!(point(&history), Some((8, vec![4])));
}

#[test]
fn two_messages_heard_together_go_together_and_other_sessions_do_not_count() {
    let body = r#"{"trigger":2}"#;
    let peer = event(
        7,
        Some(3),
        ANOTHER_SESSION,
        "message.user",
        r#"{"blocks":[]}"#,
    );
    let history = feed([
        created(),
        message(2, ALICE),
        event(3, Some(3), KERNEL, "turn.started", body),
        reply(4, 3, 3, 1),
        called(5, 3, 3),
        person(6, 3),
        peer,
        person(8, 3),
        result(9, 3, "call_4_1"),
        reply(10, 3, 9, 0),
        called(11, 3, 9),
        ended(12, 3),
    ]);
    assert_eq!(
        point(&history),
        Some((10, vec![6, 8])),
        "另一个会话的话（7）留着"
    );
}

#[test]
fn a_compaction_that_heard_the_words_goes_with_them() {
    // 结果回来以后先压缩（9，替代到 8），压完的请求（10、11）。压缩听到了 6，从它起撤。
    let body = r#"{"trigger":2}"#;
    let mut history = History::whole();
    for event in [
        created(),
        message(2, ALICE),
        event(3, Some(3), KERNEL, "turn.started", body),
        reply(4, 3, 3, 1),
        called(5, 3, 3),
        person(6, 3),
        result(7, 3, "call_4_1"),
        called(8, 3, 7),
        compacted(9, 8, 3),
        reply(10, 3, 9, 0),
        called(11, 3, 9),
        ended(12, 3),
    ] {
        history.append(event);
    }
    assert_eq!(point(&history), Some((8, vec![6])), "摘要请求 8 看到了 6");
    let mut ledger = Ledger::default();
    for event in [
        created(),
        message(2, ALICE),
        event(3, Some(3), KERNEL, "turn.started", body),
        reply(4, 3, 3, 1),
        called(5, 3, 3),
        person(6, 3),
        result(7, 3, "call_4_1"),
        called(8, 3, 7),
        compacted(9, 8, 3),
        reply(10, 3, 9, 0),
        called(11, 3, 9),
        ended(12, 3),
        event(
            13,
            None,
            ALICE,
            "turn.reverted",
            r#"{"turns":[3],"from":8,"messages":[6]}"#,
        ),
    ] {
        ledger.append(&event).unwrap();
    }
    assert_eq!(ledger.compacted(), None, "那一截里的压缩不再算数");
    assert_eq!(ledger.last_turn(), Some(turn3()), "那一轮还在");
}

#[test]
fn unheard_words_and_a_turn_without_words_mid_turn_are_undone_whole() {
    let body = r#"{"trigger":2}"#;
    let unheard = feed([
        created(),
        message(2, ALICE),
        event(3, Some(3), KERNEL, "turn.started", body),
        reply(4, 3, 3, 0),
        called(5, 3, 3),
        person(6, 3),
        ended(7, 3),
    ]);
    assert_eq!(point(&unheard), None, "没人听到的不当边界");
    let mut events = vec![created(), message(2, ALICE)];
    events.extend(turn(3, 2));
    assert_eq!(point(&feed(events)), None);
}

#[test]
fn the_ledger_checks_where_the_cut_falls() {
    let mut ledger = Ledger::default();
    for event in said_while_the_tool_ran() {
        ledger.append(&event).unwrap();
    }
    let cut = |from: u64, messages: &str| {
        event(
            11,
            None,
            ALICE,
            "turn.reverted",
            &format!(r#"{{"turns":[3],"from":{from},"messages":{messages}}}"#),
        )
    };
    let why = |event: Event| ledger.clone().append(&event).unwrap_err().why;
    assert_eq!(why(cut(3, "[]")), "the cut 3 is not inside turn 3");
    assert_eq!(why(cut(11, "[]")), "the cut 11 is not inside turn 3");
    assert_eq!(
        why(cut(8, "[9]")),
        "message 9 is not in turn 3 before the cut 8"
    );
    let only = event(
        11,
        None,
        ALICE,
        "turn.reverted",
        r#"{"turns":[3],"messages":[6]}"#,
    );
    assert_eq!(why(only), "messages come only with from");
    ledger.append(&cut(8, "[6]")).unwrap();
    let again = event(
        12,
        None,
        ALICE,
        "turn.reverted",
        r#"{"turns":[3],"from":9}"#,
    );
    assert_eq!(
        ledger.clone().append(&again).unwrap_err().why,
        "the cut 9 is not inside turn 3",
        "撤掉的那一截里不能再切"
    );
    let span = Span {
        turns: &[turn3()],
        from: Seq::new(8),
        messages: &[Seq::new(6).unwrap()],
    };
    assert!(span.covers(Some(turn3()), Seq::new(6).unwrap()));
    assert!(!span.covers(Some(turn3()), Seq::new(7).unwrap()));
}
