//! 锚怎么挑：报 0 的不算、没有请求的没有（施工 CT-3）。

use super::*;

/// 用量全 0 的不当锚（有的中转出错时也回 `ok`、四格全 0）：退到前面那条真的。另报了上下文 0 的照四项之和。
#[test]
fn a_zero_usage_is_not_an_anchor() {
    let zero = r#"{"seen":2,"endpoint":"deepseek","model":"deepseek-flash","messages":3,"usage":{"uncached":0,"cache_read":0,"cache_write":0,"output":0},"result":"ok"}"#;
    let log = history(vec![
        called(2, 2, 1, Some(100), "ok"),
        event(3, Some(2), KERNEL, "model.called", zero),
    ]);
    assert_eq!(anchor(&log).map(|a| a.seq), Seq::new(2));

    let zero_context = r#"{"seen":3,"endpoint":"deepseek","model":"deepseek-flash","messages":1,"usage":{"uncached":1,"cache_read":2,"cache_write":3,"output":4,"context":0},"result":"ok"}"#;
    let log = history(vec![event(
        4,
        Some(2),
        KERNEL,
        "model.called",
        zero_context,
    )]);
    assert_eq!(anchor(&log).map(|a| a.reported), Some(10));
}

#[test]
fn there_is_no_anchor_without_a_call() {
    assert_eq!(anchor(&History::default()), None);
}
