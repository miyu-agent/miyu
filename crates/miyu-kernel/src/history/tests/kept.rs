//! 常驻的事实（施工 KF-1，`internal/blueprint/kernel/history.md`「常驻的事实」）：每一种（同一个 `by`、同一个类别）最近一块没撤掉
//! 的带 `keep` 的常驻；压缩换掉了那一条也在；撤掉记它的那一轮没了，恢复回来；没用过 `keep` 的不记。

use super::*;

const VOICE: &str = r#"{"kind":"module","id":"voice"}"#;

/// `by` 记的一块 `kind` 类的事实，原文 `text`，`keep` 照给的。
fn fact(seq: u64, turn: Option<u64>, by: &str, kind: &str, text: &str, keep: bool) -> Event {
    let keep = if keep { r#","keep":true"# } else { "" };
    let body = format!(r#"{{"kind":"{kind}","text":"{text}"{keep}}}"#);
    event(seq, turn, by, "context.injected", &body)
}

/// 常驻的几块：序号、类别、原文。
fn standing(history: &History) -> Vec<(u64, String, String)> {
    history
        .standing()
        .into_iter()
        .map(|kept| {
            (
                kept.seq.get(),
                kept.fact.kind.as_str().to_string(),
                kept.fact.text,
            )
        })
        .collect()
}

#[test]
fn the_latest_of_each_kind_decides_and_survives_a_compaction() {
    let mut events = vec![
        created(),
        fact(2, None, VOICE, "spoken", "a", true),
        fact(3, None, VOICE, "live", "l", true),
        fact(4, None, TIMER, "spoken", "t", false),
        fact(5, None, VOICE, "spoken", "b", true),
        message(6, ALICE),
    ];
    events.extend(compaction_turn(7, 6, 6));
    let history = feed(events);
    assert!(seqs(&history).iter().all(|seq| *seq > 6), "那几条压缩掉了");
    assert_eq!(
        standing(&history),
        [
            (3, "live".to_string(), "l".to_string()),
            (5, "spoken".to_string(), "b".to_string()),
        ],
        "别的 by 同名的不算；改了原文换成新的；照序号排"
    );
}

#[test]
fn a_plain_note_withdraws_and_plain_facts_alone_are_not_recorded() {
    let history = feed([
        created(),
        fact(2, None, TIMER, "memory", "m", false),
        fact(3, None, VOICE, "spoken", "a", true),
        fact(4, None, VOICE, "spoken", "a", false),
    ]);
    assert!(standing(&history).is_empty(), "最近一块不带 keep：撤回");
    let plain = feed([created(), fact(2, None, TIMER, "memory", "m", false)]);
    assert_eq!(
        plain.kept,
        crate::history::kept::Kept::default(),
        "没用过 keep 的不记"
    );
}

#[test]
fn undoing_the_turn_that_noted_it_drops_it_and_undoing_again_brings_it_back() {
    let mut events = vec![created(), message(2, ALICE)];
    events.extend(turn(3, 2));
    events.push(message(6, ALICE));
    events.push(event(
        7,
        Some(7),
        KERNEL,
        "turn.started",
        r#"{"trigger":6}"#,
    ));
    events.push(fact(8, Some(7), VOICE, "spoken", "a", true));
    events.push(event(
        9,
        Some(7),
        KERNEL,
        "turn.ended",
        r#"{"reason":"completed"}"#,
    ));
    let mut history = feed(events.clone());
    assert_eq!(standing(&history).len(), 1);
    events.push(reverted(10, &[7]));
    history = feed(events.clone());
    assert!(standing(&history).is_empty(), "撤掉了");
    events.push(event(
        11,
        None,
        ALICE,
        "turn.unreverted",
        r#"{"turns":[7]}"#,
    ));
    history = feed(events);
    assert_eq!(standing(&history).len(), 1, "恢复回来");
}
