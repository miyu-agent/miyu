//! 平常追加不强制写盘（施工 IO-1，`store.md` 第 5 条第 4 款）：建会话、一批批追加，会话目录里一次都没有强制写盘；只有一段写满了
//! 换段时，前一段强制写一次（一段几十 MB 才一次），断电时不会有后一段、前一段却缺了一截。

use super::*;
use crate::testkit::forced_under;

#[test]
fn appending_forces_nothing_to_disk() {
    let scratch = Scratch::new();
    let dir = dir(&scratch);
    let mut log = SessionLog::create(&dir, SEGMENT_LIMIT).unwrap();
    for n in 1..=20 {
        log.append(&said_range(n, n)).unwrap();
    }
    assert_eq!(
        forced_under(&dir),
        0,
        "建会话、追加二十批，一次都没强制写盘"
    );
    drop(log);
    let (_, events) = SessionLog::open(&dir, SEGMENT_LIMIT).unwrap();
    assert_eq!(events, said_range(1, 20), "都交给了系统，读得回来");
}

#[test]
fn a_full_segment_is_forced_once_before_the_next_one() {
    let scratch = Scratch::new();
    let dir = dir(&scratch);
    // 上限只有一行那么长：每一批都开新的一段。
    let mut log = SessionLog::create(&dir, 1).unwrap();
    log.append(&said_range(1, 2)).unwrap();
    assert_eq!(forced_under(&dir), 0, "第一段还没写满时没换段");
    log.append(&said_range(3, 3)).unwrap();
    log.append(&said_range(4, 4)).unwrap();
    assert_eq!(forced_under(&dir), 2, "换了两次段，前一段各强制写一次");
    assert_eq!(forced_under(&dir.join("000000000001.jsonl")), 1);
    assert_eq!(forced_under(&dir.join("000000000003.jsonl")), 1);
    assert_eq!(
        forced_under(&dir.join("000000000004.jsonl")),
        0,
        "正在写的这一段不强制"
    );
}
