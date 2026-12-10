//! 换策略快照以后的锚（施工 PH-2，`compaction.md` 第一条第 1 款）：锚照旧用，加上锚以后每次换快照记下的前缀差；示范对话的条数
//! 变了，锚盖住的那一截跟着挪；以前的日志没有差的照旧作废锚。

use super::*;
use crate::event::Shift;

/// 新快照的哈希。
const NEW: &str = "sha256:5ed1f2a0c3b4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e";

/// 内核换快照记的那一条：前缀差 `tokens`、示范对话的条数差 `messages`。
fn swap(seq: u64, tokens: i64, messages: i64) -> Event {
    let body =
        format!(r#"{{"policy":"{NEW}","shift":{{"tokens":{tokens},"messages":{messages}}}}}"#);
    event(seq, Some(2), KERNEL, "session.policy_changed", &body)
}

/// 锚：同 [`anchored`]，之后换快照差了 `tokens`、`messages`。
fn shifted(messages: u64, reported: u64, tokens: i64, moved: i64) -> Anchor {
    Anchor {
        shift: Shift {
            tokens,
            messages: moved,
        },
        ..anchored(messages, reported)
    }
}

#[test]
fn the_anchor_carries_every_swap_after_it() {
    let mut events = vec![
        event(1, None, ALICE, "message.user", r#"{"blocks":[]}"#),
        event(2, Some(2), KERNEL, "turn.started", r#"{"trigger":1}"#),
        called(3, 2, 1, Some(100), "ok"),
        swap(4, 5000, 0),
        swap(5, -200, 2),
    ];
    let found = anchor(&history(events.clone())).expect("换快照不丢锚");
    assert_eq!(found.seq, Seq::new(3).unwrap());
    assert_eq!(
        found.shift,
        Shift {
            tokens: 4800,
            messages: 2
        }
    );
    events.push(called(6, 2, 5, Some(150), "ok"));
    let found = anchor(&history(events)).expect("有锚");
    assert_eq!(found.seq, Seq::new(6).unwrap());
    assert_eq!(found.shift, Shift::default(), "换快照以后说完的不用加");
}

/// 以前的日志：换快照那一条没有前缀差，算不出差多少，照以前的规矩作废锚，下一次说完又有。只写 `model` 的换模型不算。
#[test]
fn a_swap_from_an_old_log_drops_the_anchor() {
    let old = format!(r#"{{"policy":"{NEW}"}}"#);
    let mut events = vec![
        event(1, None, ALICE, "message.user", r#"{"blocks":[]}"#),
        event(2, Some(2), KERNEL, "turn.started", r#"{"trigger":1}"#),
        called(3, 2, 1, Some(100), "ok"),
        event(
            4,
            None,
            ALICE,
            "session.policy_changed",
            r#"{"model":"a/m"}"#,
        ),
    ];
    assert_eq!(anchor(&history(events.clone())).map(|a| a.seq), Seq::new(3));
    events.push(event(5, None, KERNEL, "session.policy_changed", &old));
    assert_eq!(anchor(&history(events.clone())), None);
    events.push(called(6, 2, 3, Some(150), "ok"));
    assert_eq!(anchor(&history(events)).map(|a| a.seq), Seq::new(6));
}

/// 工具面变大：锚加上前缀多出来的，不再停在旧锚上。
#[test]
fn a_larger_tool_face_raises_the_usage() {
    let now = request("sys", vec![user("hello"), assistant("hi"), user("abcd")]);
    assert_eq!(
        usage(&now, Some(&shifted(1, 1000, 5000, 0)), &FLAT, Scale::ONE),
        1000 + 5000 + 1
    );
}

/// 工具面变小：锚减去前缀少了的，减成负的照 0 算。
#[test]
fn a_smaller_tool_face_lowers_the_usage_but_not_below_zero() {
    let now = request("sys", vec![user("hello"), assistant("hi"), user("abcd")]);
    assert_eq!(
        usage(&now, Some(&shifted(1, 1000, -300, 0)), &FLAT, Scale::ONE),
        700 + 1
    );
    assert_eq!(
        usage(&now, Some(&shifted(1, 1000, -5000, 0)), &FLAT, Scale::ONE),
        1
    );
}

/// 示范对话多了两条：锚盖住的那一截在新请求里往后挪两条，新增的只算锚以后真新来的那一条。
#[test]
fn more_demos_move_what_the_anchor_covers() {
    let demo = "x".repeat(400);
    let now = request(
        "sys",
        vec![
            user(&demo),
            assistant(&demo),
            user("hello"),
            assistant("hi"),
            user("abcd"),
        ],
    );
    assert_eq!(
        usage(&now, Some(&shifted(1, 1000, 200, 2)), &FLAT, Scale::ONE),
        1000 + 200 + 1
    );
}

/// 示范对话少了一条：锚那次请求是一条示范加一句，新的没有示范，往前挪一条。
#[test]
fn fewer_demos_move_what_the_anchor_covers_back() {
    let now = request("sys", vec![user("hello"), assistant("hi"), user("abcd")]);
    assert_eq!(
        usage(&now, Some(&shifted(2, 1000, -100, -1)), &FLAT, Scale::ONE),
        900 + 1
    );
}

/// 挪到请求开头以前的（不该出现，兜底）：整份估。
#[test]
fn a_shift_before_the_start_estimates_the_whole() {
    let now = request("sys", vec![user("hello"), assistant("hi"), user("abcd")]);
    assert_eq!(
        usage(&now, Some(&shifted(1, 1000, 0, -5)), &FLAT, Scale::ONE),
        1 + 2 + 1 + 1
    );
}

/// 走压缩代理：本地整段估算约一百万，实测 6 万。换了快照、前缀多了一千，照实测加一千，不跳回整份本地估算。
#[test]
fn behind_a_compression_proxy_a_swap_stays_on_the_measure() {
    let system = "x".repeat(4_000_000);
    let now = request(&system, vec![user("hello"), assistant("hi"), user("abcd")]);
    let whole = usage(&now, None, &FLAT, Scale::ONE);
    let used = usage(&now, Some(&shifted(1, 60_000, 1000, 0)), &FLAT, Scale::ONE);
    assert_eq!(used, 61_001);
    assert!(whole > 15 * used, "{whole} {used}");
}
