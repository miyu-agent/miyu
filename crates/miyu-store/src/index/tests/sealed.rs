//! 封存了（施工 VL-5，`store/index.md`「一行记什么」的 `sealed`）：造的时候不是，日志里来了 `session.sealed` 就是；写进表里读得
//! 回来。会话列表照它不写 `operable`，不用整份读日志。

use super::*;

#[test]
fn a_sealed_event_marks_the_row_and_survives_the_table() {
    let mut listed = Row::new(id(), &created()).unwrap();
    assert!(!listed.sealed, "造的时候不是");
    listed.see(&event(
        r#"{"seq":2,"at":"2026-09-25T07:00:02.000Z","kind":"session.sealed","by":{"kind":"kernel"},"body":{}}"#,
    ));
    assert!(listed.sealed, "封存了");

    let scratch = Scratch::new();
    let (index, _) = open(&scratch);
    listed.mark = mark(400, 3);
    assert!(index.put(&listed, None).unwrap());
    assert_eq!(row(&index).unwrap(), listed, "写进表里读得回来");
}
