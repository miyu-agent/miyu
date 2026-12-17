//! 关没关着、沙盒开关这一刻关没关（施工 VL-4，`store/index.md`「一行记什么」的 `confined`、`unsandboxed`）：照 `session.created`
//! 起，开关跟着后来带 `sandbox` 的 `session.policy_changed` 来回换，不带它的不动；写进表里读得回来。会话列表照它写
//! `operable`，没载入的会话也不用整份读日志。

use super::*;

/// 场所会话的第一条：`confined`、`sandbox` 照写。
fn venue_created(confined: bool, sandbox: bool) -> Event {
    event(&format!(
        r#"{{"seq":1,"at":"2026-09-25T07:00:00.000Z","kind":"session.created","by":{{"kind":"kernel"}},"cause":"c1","body":{{"venue":"live:room1","policy":"sha256:97f5f58cebf9e368ddcc668976ce5da07ceb80c7be52ac6d4edcf2ac8a639894","permission":{{"level":"full","read_only":false}},"confined":{confined},"sandbox":{sandbox}}}}}"#
    ))
}

/// 第 `seq` 条：换沙盒开关；`sandbox` 是空的只换人格。
fn switched(seq: u64, sandbox: Option<bool>) -> Event {
    let body = match sandbox {
        Some(on) => format!(r#"{{"sandbox":{on}}}"#),
        None => r#"{"persona":"engineer"}"#.to_string(),
    };
    event(&format!(
        r#"{{"seq":{seq},"at":"2026-09-25T07:00:{seq:02}.000Z","kind":"session.policy_changed","by":{{"kind":"kernel"}},"body":{body}}}"#
    ))
}

#[test]
fn the_switch_follows_the_log_and_survives_the_table() {
    let local = Row::new(id(), &created()).unwrap();
    assert!(!local.confined && !local.unsandboxed, "本机的都不是");
    let mut listed = Row::new(id(), &venue_created(true, false)).unwrap();
    assert!(listed.confined && listed.unsandboxed, "造的时候关掉的");
    listed.see(&switched(2, Some(true)));
    assert!(!listed.unsandboxed, "开回来");
    listed.see(&switched(3, None));
    assert!(!listed.unsandboxed, "不带开关的不动");
    listed.see(&switched(4, Some(false)));
    assert!(listed.unsandboxed && listed.confined, "再关掉");
    assert!(
        !Row::new(id(), &venue_created(true, true))
            .unwrap()
            .unsandboxed
    );

    let scratch = Scratch::new();
    let (index, _) = open(&scratch);
    listed.mark = mark(400, 5);
    assert!(index.put(&listed, None).unwrap());
    assert_eq!(row(&index).unwrap(), listed, "写进表里读得回来");
}
