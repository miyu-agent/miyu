//! 带上了还没回复听到的话也退得回（施工 WD-10，`ledger/queue.rs`）：请求出错、被撤掉重发，她一个字都没回应过；回复、说完了的
//! 请求、压缩听到了它就退不回。

use super::*;

/// 1 创建、2 消息、3 回合开始、4 回复（看到了 3）、5 排着队的消息。
fn queued() -> Ledger {
    let mut ledger = Ledger::default();
    for event in [
        event(1, None, "session.created", CREATED),
        event(2, None, "message.user", SAID),
        event(3, Some(3), "turn.started", r#"{"trigger":2}"#),
        event(4, Some(3), "message.assistant", &reply(4, 3, 0, false)),
        event(5, Some(3), "message.user", SAID),
    ] {
        ledger.append(&event).unwrap();
    }
    ledger
}

fn called(seq: u64, seen: u64, result: &str) -> Event {
    let body = format!(r#"{{"seen":{seen},"messages":1,"result":"{result}"}}"#);
    event(seq, Some(3), "model.called", &body)
}

fn withdrawn(seq: u64) -> Event {
    event(seq, Some(3), "message.withdrawn", r#"{"messages":[5]}"#)
}

#[test]
fn a_request_that_was_superseded_or_failed_did_not_hear_it() {
    for result in ["superseded", "error"] {
        let mut ledger = queued();
        ledger.append(&called(6, 5, result)).unwrap();
        assert!(ledger.withdrawable(seq(5)), "{result}");
        assert!(ledger.queued().is_empty(), "{result}：不算排着的了");
        ledger.append(&withdrawn(7)).unwrap();
        assert!(!ledger.withdrawable(seq(5)), "{result}：退过了");
    }
}

#[test]
fn a_reply_a_finished_request_or_a_compaction_heard_it() {
    for result in ["ok", "interrupted"] {
        let mut ledger = queued();
        ledger.append(&called(6, 5, result)).unwrap();
        refused(&mut ledger, &withdrawn(7), "already heard by a reply");
    }
    // 出错前回了半截：半截回复听到了它。
    let mut ledger = queued();
    ledger
        .append(&event(
            6,
            Some(3),
            "message.assistant",
            &reply(6, 5, 0, true),
        ))
        .unwrap();
    ledger.append(&called(7, 5, "error")).unwrap();
    refused(&mut ledger, &withdrawn(8), "already heard by a reply");
    // 撤掉重发以后压了一次，替代到了它。
    let mut ledger = queued();
    ledger.append(&called(6, 5, "superseded")).unwrap();
    let compacted = event(
        7,
        Some(3),
        "context.compacted",
        r#"{"upto":5,"summary":"…"}"#,
    );
    ledger.append(&compacted).unwrap();
    refused(&mut ledger, &withdrawn(8), "already heard by a reply");
}

fn seq(n: u64) -> Seq {
    Seq::new(n).unwrap()
}
