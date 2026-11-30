//! 新版的头接管旧核心（施工 HO-1，`internal/blueprint/core.md` 第 10 条）：真的主程序、真的核心。「旧版」「新版」的核心照测试口子
//! `MIYU_TEST_CORE_VERSION` 报一个假版本（只有 `cargo test` 编出来的主程序认它）；头不带它，报的是编译时的版本。
//!
//! 头连核心以前认出在跑的核心比自己旧，叫它退下（运行日志记 `stopped reason=handover`）、拉起磁盘上的自己；同版、比自己新的不动；
//! 不写 `run/version` 的老核心照握手认；两个头同时来只拉起一个；包加的子命令转交以前也接管。

use std::path::PathBuf;
use std::process::Output;

use crate::support::{Home, count};

/// 一个比这一版旧的版本号。
const OLD: &str = "2000.1.0";

/// 在 `home` 上跑 `miyu <args>`；`version` 是拉起的核心报的假版本，没有的照编译时的。
async fn run(home: &Home, version: Option<&str>, args: &[&str]) -> Output {
    let root = home.root.path().to_path_buf();
    let mut command = crate::support::cli::command(&root, &root, "C", args);
    match version {
        Some(version) => command.env("MIYU_TEST_CORE_VERSION", version),
        None => command.env_remove("MIYU_TEST_CORE_VERSION"),
    };
    tokio::task::spawn_blocking(move || command.output().expect("跑得起来"))
        .await
        .expect("没 panic")
}

/// `run/version` 里写的。
fn recorded(home: &Home) -> String {
    std::fs::read_to_string(home.root.run().join("version"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// 起一个报 `version` 的核心，确认它在跑、记下的是这一版。
async fn running(home: &Home, version: &str) {
    let started = run(home, Some(version), &["core", "start"]).await;
    assert_eq!(started.status.code(), Some(0), "{started:?}");
    assert_eq!(recorded(home), version);
}

/// 收掉核心。
async fn stop(home: &Home) {
    let stopped = run(home, None, &["core", "stop"]).await;
    assert_eq!(stopped.status.code(), Some(0), "{stopped:?}");
}

/// 旧核心被换掉：记 `handover`，不留「人停的」记号；磁盘上的新核心起来、记下自己的版本。
#[tokio::test]
async fn an_older_core_is_handed_over_to_this_one() {
    let home = Home::new();
    running(&home, OLD).await;
    let started = run(&home, None, &["core", "start"]).await;
    assert_eq!(started.status.code(), Some(0), "{started:?}");
    let log = home.core_log();
    assert_eq!(count(&log, "stopped reason=handover"), 1, "{log}");
    assert_eq!(count(&log, "starting"), 2, "{log}");
    assert_eq!(recorded(&home), env!("CARGO_PKG_VERSION"));
    assert!(!home.root.run().join("stopped").exists(), "不是人停的");
    stop(&home).await;
}

/// 比自己新的、同版的不动。
#[tokio::test]
async fn a_newer_or_same_core_is_left_alone() {
    let home = Home::new();
    running(&home, "9999.0.0").await;
    let again = run(&home, None, &["core", "start"]).await;
    assert_eq!(again.status.code(), Some(0), "{again:?}");
    assert_eq!(count(&home.core_log(), "starting"), 1, "比自己新的不动");
    stop(&home).await;
    let started = run(&home, None, &["core", "start"]).await;
    assert_eq!(started.status.code(), Some(0), "{started:?}");
    let again = run(&home, None, &["core", "start"]).await;
    assert_eq!(again.status.code(), Some(0), "{again:?}");
    let log = home.core_log();
    assert_eq!(count(&log, "starting"), 2, "同版不动：{log}");
    assert_eq!(count(&log, "reason=handover"), 0, "{log}");
    stop(&home).await;
}

/// 这一版以前的核心不写 `run/version`：照握手的 `core.version` 认出来，照样换。
#[tokio::test]
async fn an_older_core_without_its_version_file_is_still_recognised() {
    let home = Home::new();
    running(&home, OLD).await;
    std::fs::remove_file(home.root.run().join("version")).expect("删得掉");
    let started = run(&home, None, &["core", "start"]).await;
    assert_eq!(started.status.code(), Some(0), "{started:?}");
    let log = home.core_log();
    assert_eq!(count(&log, "stopped reason=handover"), 1, "{log}");
    assert_eq!(recorded(&home), env!("CARGO_PKG_VERSION"));
    stop(&home).await;
}

/// 两个头同时来接管：都等在拉起锁上，只拉起一个新核心。
#[tokio::test]
async fn two_heads_taking_over_at_once_start_one_core() {
    let home = Home::new();
    running(&home, OLD).await;
    let (first, second) = tokio::join!(
        run(&home, None, &["core", "start"]),
        run(&home, None, &["core", "start"])
    );
    assert_eq!(first.status.code(), Some(0), "{first:?}");
    assert_eq!(second.status.code(), Some(0), "{second:?}");
    let log = home.core_log();
    assert_eq!(count(&log, "stopped reason=handover"), 1, "{log}");
    assert_eq!(count(&log, "starting"), 2, "旧的一个、新的一个：{log}");
    stop(&home).await;
}

/// 包加的子命令转交以前也接管（`miyu web` 这类）：这里的包跑的就是 `miyu` 自己，转交成 `miyu core status`，它只看、不接管，
/// 报出来的已经是新核心。
#[tokio::test]
async fn a_package_command_hands_over_before_it_runs() {
    let home = Home::new();
    let dir: PathBuf = home.root.packages().join("probe");
    std::fs::create_dir_all(&dir).expect("建得了目录");
    let manifest = "[package]\nprotocol = [1, 1]\nname = { en = \"P\" }\n\n[command]\nname = \"probe\"\nprogram = \"miyu\"\nabout = { en = \"Probe\" }\n\n[ui]\n";
    std::fs::write(dir.join("package.toml"), manifest).expect("写得进");
    running(&home, OLD).await;
    let status = run(
        &home,
        None,
        &["probe", "core", "status", "--format", "json"],
    )
    .await;
    assert_eq!(status.status.code(), Some(0), "{status:?}");
    let said: serde_json::Value = serde_json::from_slice(&status.stdout).expect("一行 JSON");
    assert_eq!(said["version"], env!("CARGO_PKG_VERSION"), "{said}");
    assert_eq!(count(&home.core_log(), "stopped reason=handover"), 1);
    stop(&home).await;
}
