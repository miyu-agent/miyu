//! 认派到一半的空子会话：顾问会话（施工 ADV-1）不是任务，父会话的日志里本来就没有它的 `job.started`，不算；子代理照算。
//! 导进来的子会话（施工 ARC-1）连同它派的不算，不管父会话的日志里有没有它。

use std::collections::BTreeSet;

use miyu_kernel::event::Event;
use miyu_kernel::id::SessionId;
use miyu_store::log::{SEGMENT_LIMIT, SessionLog};
use miyu_store::root::DataRoot;

use super::orphans;
use crate::test_support::temp_root;

const PARENT: &str = "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a10";
const AGENT: &str = "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a11";
const ADVISOR: &str = "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a12";
const IMPORTED: &str = "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a13";
const BELOW: &str = "01a0d75d-2180-7a3c-9e41-5b7d2c8f6a14";

/// 在数据根里放一个子会话 `id`：第一条是父会话造的 `session.created`，`origin` 照给的写。
fn child(root: &DataRoot, id: &str, origin: Option<&str>) {
    under(root, PARENT, id, origin);
}

/// 同 [`child`]，父会话是 `parent`。
fn under(root: &DataRoot, parent: &str, id: &str, origin: Option<&str>) {
    let origin = origin.map_or(String::new(), |origin| format!(",\"origin\":\"{origin}\""));
    let line = format!(
        "{{\"seq\":1,\"at\":\"2026-11-10T07:00:00.000Z\",\"kind\":\"session.created\",\"by\":{{\"kind\":\"session\",\"id\":\"{parent}\"}},\"cause\":\"{parent}/x\",\"body\":{{\"venue\":\"local\",\"policy\":\"sha256:97f5f58cebf9e368ddcc668976ce5da07ceb80c7be52ac6d4edcf2ac8a639894\",\"permission\":{{\"level\":\"full\",\"read_only\":false}},\"parent\":\"{parent}\",\"depth\":1{origin}}}}}"
    );
    let event = Event::from_line(&line).expect("合写法");
    let dir = root.session_dir(&SessionId::parse(id).expect("合写法"));
    let mut log = SessionLog::create(&dir, SEGMENT_LIMIT).expect("建得了");
    log.append(&[event]).expect("写得进");
}

#[test]
fn an_advisor_session_is_not_an_orphan() {
    let (root, _dir) = temp_root("orphans-advisor");
    child(&root, AGENT, None);
    child(&root, ADVISOR, Some("advisor"));
    let parent = SessionId::parse(PARENT).expect("合写法");
    let found = orphans(&root, &parent, &BTreeSet::new());
    assert_eq!(found, [SessionId::parse(AGENT).expect("合写法")]);
}

#[test]
fn an_imported_child_and_what_is_below_it_are_not_orphans() {
    let (root, _dir) = temp_root("orphans-imported");
    child(&root, AGENT, None);
    child(&root, IMPORTED, None);
    under(&root, IMPORTED, BELOW, None);
    let parent = SessionId::parse(PARENT).expect("合写法");
    let marker = root
        .session_dir(&SessionId::parse(IMPORTED).expect("合写法"))
        .join(miyu_store::bundle::MARKER);
    // 存档、转过的、平常导进来的，标记写坏了的：都是导进来的。
    for text in [
        r#"{"archive":true,"miyu":"","exported":""}"#,
        r#"{"archive":false,"miyu":"","exported":""}"#,
        "not json",
    ] {
        std::fs::write(&marker, text).expect("写得进");
        let found = orphans(&root, &parent, &BTreeSet::new());
        assert_eq!(found, [SessionId::parse(AGENT).expect("合写法")], "{text}");
    }
}
