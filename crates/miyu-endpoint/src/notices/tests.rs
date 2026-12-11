//! 包的通知限流（施工 VL-1）：同一个包同一句 10 分钟内只推一次，别的句、别的包各算各的；推了的广播里是还没换字的那一条。

use miyu_kernel::event::Said;
use miyu_kernel::time::Timestamp;

use super::{EVERY_MS, Notices, PACKAGE};

/// 钟从这一刻起：2026-12-11T00:00:00Z。
const START: i64 = 1_796_947_200_000;

fn at(ms: i64) -> Timestamp {
    Timestamp::from_unix_millis(START + ms).expect("合法的时刻")
}

fn said(key: &str) -> Said {
    Said::new(key)
}

#[test]
fn the_same_sentence_is_pushed_once_every_ten_minutes() {
    let notices = Notices::default();
    let mut pushes = notices.subscribe();
    let quota = "software/say/quota";
    assert!(notices.package("say", said(quota), at(0)));
    assert!(!notices.package("say", said(quota), at(1)), "刚推过的不推");
    assert!(
        !notices.package("say", said(quota), at(EVERY_MS - 1)),
        "差一毫秒也不推"
    );
    assert!(
        notices.package("other", said("software/other/quota"), at(2)),
        "别的包各算各的"
    );
    assert!(
        notices.package("say", said("software/say/broken"), at(3)),
        "别的句各算各的"
    );
    assert!(
        notices.package("say", said(quota), at(EVERY_MS)),
        "满 10 分钟再推"
    );
    assert!(
        !notices.package("say", said(quota), at(EVERY_MS + 1)),
        "从上一次推的那一刻重新算"
    );
    let mut got = Vec::new();
    while let Ok(line) = pushes.try_recv() {
        got.push(line);
    }
    assert_eq!(got.len(), 4, "推了四次：{got:?}");
    assert!(
        got.iter().all(|line| line.starts_with(PACKAGE)),
        "广播的是还没换字的：{got:?}"
    );
}

#[test]
fn a_written_line_is_broadcast_as_it_is() {
    let notices = Notices::default();
    let mut pushes = notices.subscribe();
    notices.send("schedule.ran", at(0), serde_json::json!({"ok": true}));
    let line = pushes.try_recv().expect("推了");
    assert!(line.starts_with('{'), "{line}");
    let line: serde_json::Value = serde_json::from_str(&line).expect("是 JSON");
    assert_eq!(line["params"]["kind"], "schedule.ran");
}
