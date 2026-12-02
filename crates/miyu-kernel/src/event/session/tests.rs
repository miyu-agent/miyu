//! 会话事件的测试：图纸上的写法读写一字不差、认得出种类；权限两格都要写；
//! 不认识的级别原样留着；坏的报错说清是哪一种；子会话带着父会话和第几层（施工 7-1）；会话用哪个模型（施工 8-8）；
//! 换模型的两格（施工 8-10）；换会话的思考强度（施工 SM-1），8-18 那时带 `model` 的一格照读得进、不算会话的；换会话的上下文
//! 上限（施工 CTX-1）；钉会话的看图模型（施工 VM-1）；钉会话的压缩触发线（施工 CT-1）；换级别带上换以前的（施工 PL-1）；场所会话的沙盒开关（施工 SEC-10）。

use super::*;
use crate::event::{Body, Event};
use crate::test_support::{event_line, read_body, rejected};

const HASH: &str = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn created(level: &str) -> String {
    format!(
        r#"{{"venue":"local","policy":"{HASH}","permission":{{"level":"{level}","read_only":false}}}}"#
    )
}

#[test]
fn session_events_from_the_drawing_round_trip() {
    match read_body("session.created", &created("full")) {
        Body::SessionCreated(created) => assert_eq!(created.venue.as_str(), "local"),
        other => panic!("{other:?}"),
    }
    read_body(
        "session.policy_changed",
        &format!(r#"{{"policy":"{HASH}"}}"#),
    );
    read_body(
        "session.policy_changed",
        r#"{"permission":{"level":"full","read_only":true}}"#,
    );
    read_body(
        "session.policy_changed",
        &format!(r#"{{"policy":"{HASH}","permission":{{"level":"full","read_only":false}}}}"#),
    );
    read_body("session.meta_changed", r#"{"title":"整理 src 目录"}"#);
    read_body("session.meta_changed", r#"{"pinned":true}"#);
    match read_body("session.recapped", r#"{"text":"在打招呼。","upto":6}"#) {
        Body::SessionRecapped(recapped) => {
            assert_eq!(
                (recapped.text.as_str(), recapped.upto.get()),
                ("在打招呼。", 6)
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_oneshot_session_says_so_and_others_do_not() {
    let oneshot = format!(
        r#"{{"venue":"local","policy":"{HASH}","permission":{{"level":"full","read_only":false}},"oneshot":true}}"#
    );
    match read_body("session.created", &oneshot) {
        Body::SessionCreated(created) => assert!(created.oneshot),
        other => panic!("{other:?}"),
    }
    match read_body("session.created", &created("full")) {
        Body::SessionCreated(created) => assert!(!created.oneshot, "不写就不是"),
        other => panic!("{other:?}"),
    }
}

/// 子会话的 `session.created` 多两格（施工 7-1）：父会话、第几层，写在最后；主会话不写，原来的日志一个字节不变。
#[test]
fn a_child_session_names_its_parent_and_depth() {
    let parent = "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a10";
    let child = format!(
        r#"{{"venue":"local","policy":"{HASH}","permission":{{"level":"full","read_only":false}},"cwd":"~/src/miyu","parent":"{parent}","depth":1}}"#
    );
    match read_body("session.created", &child) {
        Body::SessionCreated(created) => {
            assert_eq!(
                created.parent.map(|p| p.to_string()),
                Some(parent.to_string())
            );
            assert_eq!(created.depth, Some(1));
        }
        other => panic!("{other:?}"),
    }
    match read_body("session.created", &created("full")) {
        Body::SessionCreated(created) => assert_eq!((created.parent, created.depth), (None, None)),
        other => panic!("{other:?}"),
    }
    // 写成 null 的当没有。
    let nulls = created("full").replace("}}", r#"},"parent":null,"depth":null}"#);
    let line = event_line("session.created", &nulls);
    let event = Event::from_line(&line).unwrap();
    assert_eq!(
        event.to_line(),
        event_line("session.created", &created("full"))
    );
    // 父会话不合写法、层数不是整数的，读不进来。
    for (bad, why) in [
        (r#""parent":"p-1","depth":1"#, "bad session id"),
        (
            &format!(r#""parent":"{parent}","depth":-1"#) as &str,
            "invalid value",
        ),
        (
            &format!(r#""parent":"{parent}","depth":"1""#) as &str,
            "invalid type",
        ),
    ] {
        let body = created("full").replace("}}", &format!("}},{bad}}}"));
        rejected::<Event>(&event_line("session.created", &body), why);
    }
}

/// 会话用哪个模型（施工 8-8）：写在最后，读写一字不差；以前的日志没有这一格，照没有读，写回去一个字节不变；`null` 当没有。
#[test]
fn a_session_records_its_model_and_old_logs_read_without_it() {
    let parent = "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a10";
    for model in [
        "deepseek/deepseek-flash",
        "@free",
        "openrouter/deepseek/deepseek-v4",
    ] {
        let body = created("full").replace("}}", &format!(r#"}},"model":"{model}"}}"#));
        match read_body("session.created", &body) {
            Body::SessionCreated(created) => assert_eq!(created.model.as_deref(), Some(model)),
            other => panic!("{other:?}"),
        }
    }
    let child = format!(
        r#"{{"venue":"local","policy":"{HASH}","permission":{{"level":"full","read_only":false}},"cwd":"~/src/miyu","parent":"{parent}","depth":1,"model":"@free"}}"#
    );
    read_body("session.created", &child);
    match read_body("session.created", &created("full")) {
        Body::SessionCreated(created) => assert_eq!(created.model, None, "以前的日志没有"),
        other => panic!("{other:?}"),
    }
    let nulled = created("full").replace("}}", r#"},"model":null}"#);
    let event = Event::from_line(&event_line("session.created", &nulled)).unwrap();
    assert_eq!(
        event.to_line(),
        event_line("session.created", &created("full"))
    );
    let wrong = created("full").replace("}}", r#"},"model":3}"#);
    rejected::<Event>(&event_line("session.created", &wrong), "invalid type");
}

/// 换模型（施工 8-10）：`model`、`replaced` 两格写在最后，读写一字不差；以前的日志没有这两格，照没有读，写回去一个字节不
/// 变；`null` 当没有；不是字的读不进来。
#[test]
fn a_policy_change_records_the_model_and_what_it_replaced() {
    for body in [
        r#"{"model":"@free"}"#,
        r#"{"model":"deepseek/deepseek-flash","replaced":"claude/opus"}"#,
        r#"{"permission":{"level":"full","read_only":true},"model":"a/m"}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        let event = Event::from_line(&line).unwrap();
        assert_eq!(event.to_line(), line, "一字不差");
    }
    match read_body(
        "session.policy_changed",
        r#"{"model":"deepseek/deepseek-flash","replaced":"claude/opus"}"#,
    ) {
        Body::PolicyChanged(changed) => assert_eq!(
            (changed.model.as_deref(), changed.replaced.as_deref()),
            (Some("deepseek/deepseek-flash"), Some("claude/opus"))
        ),
        other => panic!("{other:?}"),
    }
    match read_body(
        "session.policy_changed",
        r#"{"permission":{"level":"full","read_only":false}}"#,
    ) {
        Body::PolicyChanged(changed) => {
            assert_eq!(
                (changed.model, changed.replaced),
                (None, None),
                "以前的日志"
            );
        }
        other => panic!("{other:?}"),
    }
    let nulled =
        r#"{"permission":{"level":"full","read_only":false},"model":null,"replaced":null}"#;
    let event = Event::from_line(&event_line("session.policy_changed", nulled)).unwrap();
    assert_eq!(
        event.to_line(),
        event_line(
            "session.policy_changed",
            r#"{"permission":{"level":"full","read_only":false}}"#
        )
    );
    for wrong in [r#"{"model":3}"#, r#"{"model":"a/m","replaced":["b/m"]}"#] {
        let line = event_line("session.policy_changed", wrong);
        rejected::<Event>(&line, "body of session.policy_changed not readable");
    }
}

/// 换级别带上换以前的（施工 PL-1）：`from` 写在最后，两格都写，读写一字不差；以前的日志没有这一格，照没有读，写回去一个
/// 字节不变；`null` 当没有；少一格的读不进来。
#[test]
fn a_policy_change_records_the_permission_it_switched_from() {
    let both = r#"{"permission":{"level":"full","read_only":true},"from":{"level":"full","read_only":false}}"#;
    let line = event_line("session.policy_changed", both);
    let event = Event::from_line(&line).unwrap();
    assert_eq!(event.to_line(), line, "一字不差");
    match event.body {
        Body::PolicyChanged(changed) => assert_eq!(
            changed.from,
            Some(Permission {
                level: Level::Full,
                read_only: false
            })
        ),
        other => panic!("{other:?}"),
    }
    let old = event_line(
        "session.policy_changed",
        r#"{"permission":{"level":"full","read_only":true}}"#,
    );
    let event = Event::from_line(&old).unwrap();
    assert_eq!(event.to_line(), old, "以前的日志写回去一个字节不变");
    assert!(matches!(
        &event.body,
        Body::PolicyChanged(changed) if changed.from.is_none()
    ));
    let nulled = r#"{"permission":{"level":"full","read_only":true},"from":null}"#;
    let event = Event::from_line(&event_line("session.policy_changed", nulled)).unwrap();
    assert_eq!(event.to_line(), old, "null 当没有");
    let half = r#"{"permission":{"level":"full","read_only":true},"from":{"level":"full"}}"#;
    rejected::<Event>(
        &event_line("session.policy_changed", half),
        "body of session.policy_changed not readable",
    );
}

/// 换会话的思考强度（施工 SM-1）：`effort` 写在最后，`level` 总是写（回到跟着配置的写 `null`），读写一字不差；和 `model`
/// 能在同一条里；`effort` 写 `null` 当没有；`level` 不是字也不是 `null` 的读不进来。
#[test]
fn a_policy_change_records_the_session_effort() {
    for body in [
        r#"{"effort":{"level":"high"}}"#,
        r#"{"effort":{"level":null}}"#,
        r#"{"model":"@free","effort":{"level":"off"}}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        assert_eq!(Event::from_line(&line).unwrap().to_line(), line, "一字不差");
    }
    match read_body("session.policy_changed", r#"{"effort":{"level":null}}"#) {
        Body::PolicyChanged(changed) => {
            let effort = changed.effort.expect("有");
            assert_eq!(effort.session(), Some(None), "回到跟着配置");
        }
        other => panic!("{other:?}"),
    }
    let nulled = event_line("session.policy_changed", r#"{"model":"a/m","effort":null}"#);
    assert_eq!(
        Event::from_line(&nulled).unwrap().to_line(),
        event_line("session.policy_changed", r#"{"model":"a/m"}"#)
    );
    for wrong in [r#"{"effort":{"level":3}}"#, r#"{"effort":"high"}"#] {
        let line = event_line("session.policy_changed", wrong);
        rejected::<Event>(&line, "body of session.policy_changed not readable");
    }
}

/// 换会话的上下文上限（施工 CTX-1）：`context` 写在最后，`tokens` 总是写（去掉的写 `null`），读写一字不差；和别的能在同一条
/// 里；`context` 写 `null` 当没有；`tokens` 不是非负整数的读不进来。
#[test]
fn a_policy_change_records_the_context_cap() {
    for body in [
        r#"{"context":{"tokens":128000}}"#,
        r#"{"context":{"tokens":null}}"#,
        r#"{"model":"a/m","effort":{"level":"high"},"context":{"tokens":1000000}}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        assert_eq!(Event::from_line(&line).unwrap().to_line(), line, "一字不差");
    }
    match read_body("session.policy_changed", r#"{"context":{"tokens":null}}"#) {
        Body::PolicyChanged(changed) => {
            assert_eq!(changed.context, Some(ContextCap { tokens: None }), "去掉");
        }
        other => panic!("{other:?}"),
    }
    let nulled = event_line(
        "session.policy_changed",
        r#"{"model":"a/m","context":null}"#,
    );
    assert_eq!(
        Event::from_line(&nulled).unwrap().to_line(),
        event_line("session.policy_changed", r#"{"model":"a/m"}"#)
    );
    for wrong in [
        r#"{"context":{"tokens":-1}}"#,
        r#"{"context":{"tokens":"128k"}}"#,
        r#"{"context":128000}"#,
    ] {
        let line = event_line("session.policy_changed", wrong);
        rejected::<Event>(&line, "body of session.policy_changed not readable");
    }
}

/// 钉会话的看图模型（施工 VM-1）：`vision` 写在最后，写法同 `model`、空的是去掉，读写一字不差；和别的能在同一条里；写
/// `null` 当没有；不是字的读不进来。
#[test]
fn a_policy_change_records_the_vision_pin() {
    for body in [
        r#"{"vision":"b/v"}"#,
        r#"{"vision":""}"#,
        r#"{"model":"a/m","context":{"tokens":128000},"vision":"@eyes"}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        assert_eq!(Event::from_line(&line).unwrap().to_line(), line, "一字不差");
    }
    let nulled = event_line("session.policy_changed", r#"{"model":"a/m","vision":null}"#);
    assert_eq!(
        Event::from_line(&nulled).unwrap().to_line(),
        event_line("session.policy_changed", r#"{"model":"a/m"}"#)
    );
    let line = event_line("session.policy_changed", r#"{"vision":3}"#);
    rejected::<Event>(&line, "body of session.policy_changed not readable");
}

/// 钉会话的压缩触发线（施工 CT-1）：`compaction_line` 写在最后，`percent` 总是写、`null` 是去掉，读写一字不差；和别的能在同一条里；
/// 外层写 `null` 当没有；不是整数的读不进来。
#[test]
fn a_policy_change_records_the_line_pin() {
    for body in [
        r#"{"compaction_line":{"percent":50}}"#,
        r#"{"compaction_line":{"percent":null}}"#,
        r#"{"model":"a/m","vision":"@eyes","compaction_line":{"percent":95}}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        assert_eq!(Event::from_line(&line).unwrap().to_line(), line, "一字不差");
    }
    let nulled = event_line(
        "session.policy_changed",
        r#"{"model":"a/m","compaction_line":null}"#,
    );
    assert_eq!(
        Event::from_line(&nulled).unwrap().to_line(),
        event_line("session.policy_changed", r#"{"model":"a/m"}"#)
    );
    let line = event_line(
        "session.policy_changed",
        r#"{"compaction_line":{"percent":"50"}}"#,
    );
    rejected::<Event>(&line, "body of session.policy_changed not readable");
}

/// 场所的语音上限（施工 VM-2）：`voice_max_ms` 写在最后，读写一字不差；和别的能在同一条里；写 `null` 当没有；不是整数的读不进来。
#[test]
fn a_policy_change_records_the_venue_voice_limit() {
    for body in [
        r#"{"voice_max_ms":60000}"#,
        r#"{"permission":{"level":"full","read_only":true},"from":{"level":"full","read_only":false},"voice_max_ms":30000}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        assert_eq!(Event::from_line(&line).unwrap().to_line(), line, "一字不差");
    }
    let nulled = event_line(
        "session.policy_changed",
        r#"{"model":"a/m","voice_max_ms":null}"#,
    );
    assert_eq!(
        Event::from_line(&nulled).unwrap().to_line(),
        event_line("session.policy_changed", r#"{"model":"a/m"}"#)
    );
    let line = event_line("session.policy_changed", r#"{"voice_max_ms":"60000"}"#);
    rejected::<Event>(&line, "body of session.policy_changed not readable");
}

/// 场所会话的沙盒开关（施工 SEC-10）：`session.created` 只在关掉时写 `"sandbox":false`，写在最后，没写的照开着读、写回去一个字节
/// 不变；`session.policy_changed` 的 `sandbox` 写在最后，两个值都读写一字不差；不是布尔的读不进来。
#[test]
fn the_sandbox_switch_is_recorded_only_when_off_and_changes_both_ways() {
    let off = created("full").replace("}}", r#"},"confined":true,"sandbox":false}"#);
    let line = event_line("session.created", &off);
    assert_eq!(Event::from_line(&line).unwrap().to_line(), line, "一字不差");
    match read_body("session.created", &off) {
        Body::SessionCreated(created) => assert!(!created.sandbox),
        other => panic!("{other:?}"),
    }
    match read_body("session.created", &created("full")) {
        Body::SessionCreated(created) => assert!(created.sandbox, "以前的日志没有，照开着"),
        other => panic!("{other:?}"),
    }
    let on = created("full").replace("}}", r#"},"sandbox":true}"#);
    assert_eq!(
        Event::from_line(&event_line("session.created", &on))
            .unwrap()
            .to_line(),
        event_line("session.created", &created("full")),
        "开着的不写"
    );
    for body in [
        r#"{"sandbox":false}"#,
        r#"{"sandbox":true}"#,
        r#"{"voice_max_ms":30000,"sandbox":false}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        assert_eq!(Event::from_line(&line).unwrap().to_line(), line, "一字不差");
    }
    let line = event_line("session.policy_changed", r#"{"sandbox":"false"}"#);
    rejected::<Event>(&line, "body of session.policy_changed not readable");
}

/// 施工 8-18 的日志里 `effort` 多一个 `model`（会话给那一个模型记的一档）；8-18（补）去掉了那一层。SM-1 起照样读得进、写回去
/// 一字不差，但不算会话的一档（`Effort::session` 是 `None`）。
#[test]
fn an_8_18_effort_cell_round_trips_and_is_not_the_session_s() {
    for body in [
        r#"{"effort":{"model":"deepseek/deepseek-v4","level":"high"}}"#,
        r#"{"effort":{"model":"deepseek/deepseek-v4","level":null}}"#,
        r#"{"model":"@free","effort":{"model":"a/m","level":"off"}}"#,
    ] {
        let line = event_line("session.policy_changed", body);
        let event = Event::from_line(&line).unwrap_or_else(|e| panic!("{body}：应该读得进：{e}"));
        assert_eq!(event.to_line(), line, "一字不差");
        match event.body {
            Body::PolicyChanged(changed) => {
                assert_eq!(changed.effort.expect("有").session(), None, "{body}")
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn each_level_reads_into_its_own_variant() {
    match read_body("session.created", &created("full")) {
        Body::SessionCreated(created) => assert_eq!(created.permission.level, Level::Full),
        other => panic!("{other:?}"),
    }
}

/// A16 以前的工作区 `workspace` 不再读成完全放开（施工 AUD-4：还没发版，旧会话直接删，不留这一行）：同别的不认识的级别，
/// 原样留着、原样写出去，用到它的地方按只读算。
#[test]
fn the_old_workspace_level_is_unknown_like_any_other() {
    let level: Level = serde_json::from_str(r#""workspace""#).expect("读得出");
    assert_eq!(level, Level::Other("workspace".to_string()));
    assert_eq!(
        serde_json::to_string(&level).expect("写得出"),
        r#""workspace""#
    );
    let permission = Permission {
        level,
        read_only: false,
    };
    assert_eq!(crate::facts::effective_level(&permission), "read_only");
}

#[test]
fn an_unknown_level_is_kept_as_it_is() {
    match read_body("session.created", &created("sandboxed")) {
        Body::SessionCreated(created) => {
            assert_eq!(
                created.permission.level,
                Level::Other("sandboxed".to_string())
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn permission_needs_both_fields() {
    let line = event_line(
        "session.policy_changed",
        r#"{"permission":{"level":"full"}}"#,
    );
    rejected::<Event>(&line, "read_only");
}

#[test]
fn broken_session_bodies_say_which_kind() {
    let line = event_line(
        "session.created",
        &created("full").replace("\"local\"", "7"),
    );
    rejected::<Event>(&line, "body of session.created not readable");
    let line = event_line("session.meta_changed", r#"{"pinned":"yes"}"#);
    rejected::<Event>(&line, "body of session.meta_changed not readable");
    // 回顾两格都要写（施工 3-8 四补）。
    for body in [r#"{"upto":6}"#, r#"{"text":"x"}"#] {
        let line = event_line("session.recapped", body);
        rejected::<Event>(&line, "body of session.recapped not readable");
    }
}
