//! 核心自己记内存账（施工 V-4，`internal/blueprint/heap.md`「自己记账」）：运行日志到了 `debug` 才记（施工 ML-1），开始记时记一行，
//! 到点看一眼、变了才记（施工 IDLE-1），安静下来时涨得快的多记一行（施工 V-6 下）；量不出来的平台（Windows）不起、不写文件。
//!
//! 自己一个程序（`Cargo.toml` 另列）：记的是整个进程的内存，和别的测试并在一个程序里，它们并着分配的也算进涨幅。
//! 「没涨够不采」那一步在 macOS 上多采过一次，查下来不是这个（窗口里只涨了几百 KiB），是采样先写行、后记账：`start` 那一行
//! 刚看得见时安静下来，照还没记的 0 比（施工 FL-2 改成先记后写）。

mod support;

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::watch;

use miyu_core::memlog::{self, FILE, Timing};
use miyu_session::testkit::Script;

use support::Home;

/// 这几条一条一条跑（施工 IDLE-1）：并着跑时别人分配的也算进自己的涨幅，别人起核心也会让「没变」的那几眼变了。
static ALONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// 开着的开关（运行日志到了 `debug`）：发的那一头要留着，丢了开关就停在最后的值上。
fn on() -> (watch::Sender<bool>, watch::Receiver<bool>) {
    watch::channel(true)
}

/// 记下的几行。
fn lines(home: &Home) -> Vec<Value> {
    std::fs::read_to_string(home.root.logs().join(FILE))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("一行一个 JSON"))
        .collect()
}

/// 等到记下的行里有 `why` 是 `wanted` 的，交回全部的行。
async fn until_why(home: &Home, wanted: &str) -> Vec<Value> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let lines = lines(home);
        if lines.iter().any(|line| line["why"] == wanted) {
            return lines;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "等不到 {wanted}：{lines:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn the_core_samples_itself_at_start_and_on_the_tick() {
    let _alone = ALONE.lock().await;
    let home = Home::new();
    let core = home.core(Arc::new(Script::new([])), "t");
    // 没变也每次都采（施工 IDLE-1：不然 RSS、会话数不变的不采）。
    let timing = Timing {
        every: Duration::from_millis(200),
        moved: u64::MAX,
        beat: Duration::ZERO,
        grew: u64::MAX,
    };
    let switch = on();
    let sampling = memlog::spawn(&core, &home.root.logs(), timing, switch.1.clone());
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        assert!(sampling.is_none(), "量不出来的平台不起");
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(lines(&home).is_empty());
        return;
    }
    let lines = until_why(&home, "tick").await;
    assert_eq!(lines[0]["why"], "start", "{lines:?}");
    let first = &lines[0];
    assert!(first["rss"].as_u64().is_some_and(|rss| rss > 0), "{first}");
    let measured = if cfg!(target_os = "linux") {
        "pss"
    } else {
        "footprint"
    };
    assert!(
        first[measured].as_u64().is_some_and(|bytes| bytes > 0),
        "{first}"
    );
    assert_eq!(first["sessions"], 0);
    assert!(first["at"].as_str().is_some_and(|at| at.ends_with('Z')));
    assert_eq!(
        first.get("heap").is_some(),
        cfg!(target_env = "gnu"),
        "glibc 上带堆的统计：{first}"
    );
    if let Some(sampling) = sampling {
        sampling.task.abort();
    }
}

#[tokio::test]
async fn an_idle_core_writes_nothing_until_something_changes() {
    // 施工 IDLE-1：到点看一眼，RSS、会话数都没变、没到心跳的不采、不写；RSS 一变就采。
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        return;
    }
    let _alone = ALONE.lock().await;
    let home = Home::new();
    let core = home.core(Arc::new(Script::new([])), "t");
    let timing = Timing {
        every: Duration::from_millis(20),
        moved: 16 * 1024 * 1024,
        beat: Duration::from_secs(3600),
        grew: u64::MAX,
    };
    let switch = on();
    let sampling =
        memlog::spawn(&core, &home.root.logs(), timing, switch.1.clone()).expect("量得出");
    until_why(&home, "start").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(lines(&home).len(), 1, "看了十几眼，都没变");
    // 192 MiB、每一页都写过：真的进了物理内存。比别的测试放掉的 64 MiB 大得多：macOS 的分配器放掉的页还算在 RSS 里，新分配
    // 先用它们，只分 64 MiB 的话 RSS 可能一点不涨（CI 的 macOS 上红过）。
    let held = vec![1u8; 192 * 1024 * 1024];
    let lines = until_why(&home, "tick").await;
    assert_eq!(lines.len(), 2, "{lines:?}");
    std::hint::black_box(&held);
    sampling.task.abort();
}

#[tokio::test]
async fn growing_fast_takes_one_more_sample_when_things_settle() {
    // 施工 V-6 下：两次之间不再定时看一眼；安静下来时看，涨够了的多采一次，没涨够的不采。
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        return;
    }
    let _alone = ALONE.lock().await;
    let home = Home::new();
    let core = home.core(Arc::new(Script::new([])), "t");
    let timing = Timing {
        every: Duration::from_secs(3600),
        grew: 16 * 1024 * 1024,
        ..Timing::default()
    };
    let switch = on();
    let sampling =
        memlog::spawn(&core, &home.root.logs(), timing, switch.1.clone()).expect("量得出");
    until_why(&home, "start").await;
    sampling.ledger.settled().await;
    assert_eq!(lines(&home).len(), 1, "没涨够不采");
    // 64 MiB、每一页都写过：真的进了物理内存。
    let held = vec![1u8; 64 * 1024 * 1024];
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(lines(&home).len(), 1, "不定时看：不安静下来不采");
    sampling.ledger.settled().await;
    let lines = lines(&home);
    assert_eq!(
        lines
            .iter()
            .map(|line| line["why"].clone())
            .collect::<Vec<_>>(),
        ["start", "grew"]
    );
    std::hint::black_box(&held);
    sampling.task.abort();
}

#[tokio::test]
async fn nothing_is_recorded_unless_the_log_reaches_debug() {
    // 施工 ML-1（2026-12-05 主人定）：内存账是排查用的，运行日志没到 `debug` 时一行不记、文件不建、不定时看；
    // 调到 `debug` 当场开始记（先记一行 `start`），调回去当场停，安静下来时也不看。
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        return;
    }
    let _alone = ALONE.lock().await;
    let home = Home::new();
    let core = home.core(Arc::new(Script::new([])), "t");
    // 开着的话每一眼都采、安静下来也采：关着时一行都不该有。
    let timing = Timing {
        every: Duration::from_millis(20),
        moved: 0,
        beat: Duration::ZERO,
        grew: 0,
    };
    let (switch, recording) = watch::channel(false);
    let sampling = memlog::spawn(&core, &home.root.logs(), timing, recording).expect("量得出");
    tokio::time::sleep(Duration::from_millis(300)).await;
    sampling.ledger.settled().await;
    assert!(
        !home.root.logs().join(FILE).exists(),
        "没到 debug：不建文件、不记"
    );
    switch.send_replace(true);
    until_why(&home, "tick").await;
    switch.send_replace(false);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let stopped = lines(&home).len();
    tokio::time::sleep(Duration::from_millis(300)).await;
    sampling.ledger.settled().await;
    assert_eq!(lines(&home).len(), stopped, "调回去以后不再记");
    assert_eq!(lines(&home)[0]["why"], "start", "开始记的第一行是 start");
    sampling.task.abort();
}
