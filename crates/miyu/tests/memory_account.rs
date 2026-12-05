//! 核心的内存账（施工 V-4，`internal/blueprint/heap.md`「自己记账」）跟着运行日志的级别（施工 ML-1）：真的拉起 `miyu core`，
//! 默认的级别不记，`MIYU_LOG=debug` 的记。从 `core.rs` 挪出来（那一份到了 500 行）。

use std::process::Command;

use crate::support::{Home, hello, within};
use miyu_ipc::connect_or_start;

/// 内存账（施工 V-4，`heap.md`「自己记账」）只在运行日志到了 `debug` 时记（施工 ML-1）：默认的级别起来、停下，不建
/// `state/logs/memory.jsonl`；`MIYU_LOG=debug` 起来的，Linux、macOS 上有一行 `start`，带 RSS。量不出来的平台都不建。
#[tokio::test]
async fn the_core_keeps_its_memory_account_only_at_debug() {
    let account = |home: &Home| home.root.logs().join("memory.jsonl");
    let plain = Home::new();
    run_once(&plain, |command| command).await;
    assert!(!account(&plain).exists(), "默认的级别不记");
    let debug = Home::new();
    run_once(&debug, |mut command| {
        command.env("MIYU_LOG", "debug");
        command
    })
    .await;
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        assert!(!account(&debug).exists(), "量不出来的平台不记");
        return;
    }
    let text = std::fs::read_to_string(account(&debug)).expect("记了");
    let first: serde_json::Value =
        serde_json::from_str(text.lines().next().expect("至少一行")).expect("一行一个 JSON");
    assert_eq!(first["why"], "start", "{text}");
    assert!(first["rss"].as_u64().is_some_and(|rss| rss > 0), "{text}");
}

/// 照 `adjust` 改过的命令拉起核心、握手，等它空闲退掉。
async fn run_once(home: &Home, adjust: impl Fn(Command) -> Command) {
    let (connection, token) = within("拉起", connect_or_start(&home.root, || adjust(home.core())))
        .await
        .expect("拉得起");
    let reply = hello(connection, &token).await;
    assert!(reply.get("error").is_none(), "{reply}");
    home.until_stopped().await;
}
