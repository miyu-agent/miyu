//! 什么时候采、一行长什么样。

use super::*;

fn timing() -> Timing {
    Timing::default()
}

#[test]
fn growing_fast_is_32_mib_over_the_last_sample() {
    let mib = 1024 * 1024;
    let t = timing();
    assert!(grew(100 * mib, 132 * mib, &t));
    assert!(!grew(100 * mib, 131 * mib, &t), "没涨够");
    assert!(!grew(100 * mib, 50 * mib, &t), "落了不算");
    assert!(!grew(u64::MAX - 1, u64::MAX - 1, &t), "加不溢出");
}

#[test]
fn an_unchanged_core_is_sampled_only_on_the_beat() {
    // 施工 IDLE-1：空闲的核心 RSS、会话数都不变，原来每分钟采一行、写一次盘，现在半小时一行。
    let (mib, t) = (1024 * 1024, timing());
    let minute = Duration::from_secs(60);
    assert!(!worth((100 * mib, 1), (Some(100 * mib), 1), minute, &t));
    assert!(
        !worth((100 * mib, 1), (Some(101 * mib - 1), 1), minute, &t),
        "差不到 1 MiB"
    );
    assert!(!worth((100 * mib, 1), (Some(99 * mib + 1), 1), minute, &t));
    assert!(
        worth((100 * mib, 1), (Some(101 * mib), 1), minute, &t),
        "涨了 1 MiB"
    );
    assert!(
        worth((100 * mib, 1), (Some(99 * mib), 1), minute, &t),
        "落了 1 MiB 也算"
    );
    assert!(
        worth((100 * mib, 1), (Some(100 * mib), 2), minute, &t),
        "会话数变了"
    );
    assert!(
        worth((100 * mib, 1), (None, 1), minute, &t),
        "读不到的照旧采"
    );
    assert!(!worth(
        (100 * mib, 1),
        (Some(100 * mib), 1),
        t.beat - Duration::from_millis(1),
        &t
    ));
    assert!(
        worth((100 * mib, 1), (Some(100 * mib), 1), t.beat, &t),
        "满半小时"
    );
}

#[test]
fn a_line_has_its_fields_in_order() {
    let at = Timestamp::parse("2026-10-11T05:32:08.270Z").expect("合写法");
    let usage = Usage {
        rss: 50,
        pss: Some(40),
        private: Some(30),
        anon: Some(20),
        swap: Some(0),
        footprint: None,
    };
    let heap = Stats {
        arenas: 9,
        mmapped: 8,
        used: 7,
        free: 2,
    };
    assert_eq!(
        line(at, Why::Start, &usage, Some(&heap), 3),
        r#"{"anon":20,"at":"2026-10-11T05:32:08.270Z","heap":{"arenas":9,"free":2,"mmapped":8,"used":7},"private":30,"pss":40,"rss":50,"sessions":3,"swap":0,"why":"start"}"#
    );
    assert_eq!(
        line(at, Why::Grew, &usage, None, 0),
        r#"{"anon":20,"at":"2026-10-11T05:32:08.270Z","private":30,"pss":40,"rss":50,"sessions":0,"swap":0,"why":"grew"}"#,
        "没有堆的统计不写 heap"
    );
    let mac = Usage {
        rss: 50,
        footprint: Some(45),
        ..Usage::default()
    };
    assert_eq!(
        line(at, Why::Tick, &mac, None, 1),
        r#"{"at":"2026-10-11T05:32:08.270Z","footprint":45,"rss":50,"sessions":1,"why":"tick"}"#,
        "macOS 上量得出的只有 rss 和 footprint，别的不写"
    );
    assert_eq!(Why::Tick.as_str(), "tick");
}
