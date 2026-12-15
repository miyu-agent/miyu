//! 人停的那一句进快照（施工 7-2 补，`internal/blueprint/policy.md` 的 `CoreTexts` 那张表里的 `jobs`）：出厂的快照带着、交给
//! 组装器；以前造的快照里没有，读成空的，读进来再写出去一字不差。

use crate::snapshot::Snapshot;
use crate::test_support::*;

#[test]
fn the_stopped_by_user_line_goes_in_and_older_snapshots_lack_it() {
    let snapshot = engineer();
    let line = include_str!("../../../../resources/core/jobs/stopped-by-user.txt");
    let jobs = snapshot.core.jobs.as_ref().expect("出厂的有回报的写法");
    assert_eq!(jobs.rendered().unwrap().stopped_by_user, line);
    let text = String::from_utf8(snapshot.to_bytes()).unwrap();
    let field = r#","stopped_by_user":"The user stopped this.\n""#;
    assert!(text.contains(field), "{text}");
    let older = text.replace(field, "");
    let read = Snapshot::from_bytes(older.as_bytes()).unwrap();
    assert_eq!(read.to_bytes(), older.as_bytes(), "读进来再写出去一字不差");
    let jobs = read.core.jobs.expect("别的写法还在");
    assert_eq!(jobs.rendered().unwrap().stopped_by_user, "");
}

/// 写还在跑的那三份（施工 SA-1）：出厂的快照带着，内核照它记回报那一刻还有谁在跑；以前造的快照里没有，读成空的、不记，
/// 读进来再写出去一字不差；只少一份的也不记。
#[test]
fn the_still_running_texts_go_in_and_older_snapshots_lack_them() {
    let snapshot = engineer();
    assert!(snapshot.reports().unwrap().others, "出厂的快照记");
    let text = String::from_utf8(snapshot.to_bytes()).unwrap();
    let fields = [
        r#","subagent_running":"Still running: {jobs}.\n""#,
        r#","subagent_running_job":"{job} \"{title}\"""#,
        r#","subagent_none_running":"No other subagents are running.\n""#,
    ];
    let mut older = text.clone();
    for field in fields {
        assert!(text.contains(field), "{field}：{text}");
        older = older.replace(field, "");
    }
    let read = Snapshot::from_bytes(older.as_bytes()).unwrap();
    assert_eq!(read.to_bytes(), older.as_bytes(), "读进来再写出去一字不差");
    assert!(!read.reports().unwrap().others, "以前造的不记");
    let rendered = read.core.jobs.as_ref().unwrap().rendered().unwrap();
    assert_eq!(rendered.subagent_none_running, "");
    let missing_one = text.replace(fields[2], "");
    let read = Snapshot::from_bytes(missing_one.as_bytes()).unwrap();
    assert!(!read.reports().unwrap().others, "少一份的也不记");
}
