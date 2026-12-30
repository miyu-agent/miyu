//! 按需启动的 MCP 服务，见 `internal/blueprint/mcp.md`「按需进程」。

use std::sync::Arc;

use miyu_session::testkit::{Play, Script};

use crate::support::extensions::read;
use crate::support::mcp::*;
use crate::support::{Client, Home};

#[tokio::test]
async fn stdio_mcp_sleeps_and_wakes_on_an_allowed_call() {
    let home = Home::new();
    let (path, record) = recording(&home, "probe");
    home.write(
        "etc/config.toml",
        &format!(
            "{}idle_seconds = 1\n",
            mine(&record).replace("timeout_ms = 1000", "timeout_ms = 10000")
        ),
    );
    let script = Script::new([
        Play::calls(&[
            ("mcp__probe__echo", r#"{"text":"a"}"#),
            ("mcp__probe__echo", r#"{"text":"b"}"#),
        ]),
        Play::Says("好了。"),
    ]);
    let first = configured(&home, &script);
    first.start_extensions();
    let mut client = Client::connect(Arc::clone(&first));
    client.hello().await;
    assert_eq!(listed(&mut client, "probe").await["idle_seconds"], 1);
    until_count(&path, "tools/list", 1).await;
    until_count(&path, "eof", 1).await;
    until_state(&mut client, "dormant").await;
    first.stop_extensions().await;
    drop(client);
    drop(first);

    let second = configured(&home, &script);
    second.start_extensions();
    let mut client = Client::connect(Arc::clone(&second));
    client.hello().await;
    assert_eq!(listed(&mut client, "probe").await["state"], "dormant");
    assert_eq!(read(&path).matches("tools/list").count(), 1);
    let session = open(&mut client).await;
    client.say("s1", &session, "调两次。").await;
    home.until_turns(&session, 1).await;
    assert_eq!(
        results(&home, &session),
        [
            ("mcp__probe__echo".to_string(), "a".to_string(), false, 0),
            ("mcp__probe__echo".to_string(), "b".to_string(), false, 0)
        ]
    );
    assert_eq!(read(&path).matches("tools/list").count(), 2);
    assert_eq!(read(&path).matches("tools/call").count(), 2);
    until_count(&path, "eof", 2).await;
    until_state(&mut client, "dormant").await;
    second.stop_extensions().await;
}

#[tokio::test]
async fn stdio_mcp_with_prompts_or_resources_stays_running() {
    for capability in ["prompts", "resources"] {
        let home = Home::new();
        let (path, record) = recording(&home, "probe");
        let config = mine(&record).replace(
            &format!("'{record}']"),
            &format!("'{record}', '{capability}']"),
        );
        home.write("etc/config.toml", &format!("{config}idle_seconds = 1\n"));
        let core = configured(&home, &Script::new([]));
        core.start_extensions();
        let mut client = Client::connect(Arc::clone(&core));
        client.hello().await;
        until_state(&mut client, "running").await;
        tokio::time::sleep(std::time::Duration::from_millis(1250)).await;
        assert_eq!(listed(&mut client, "probe").await["state"], "running");
        assert!(!read(&path).contains("eof"));
        core.stop_extensions().await;
    }
}

#[tokio::test]
async fn stdio_mcp_does_not_call_a_tool_whose_access_changed_on_wake() {
    let home = Home::new();
    let (path, record) = recording(&home, "probe");
    let marker = path.with_extension("write-echo");
    let config = mine(&record)
        .replace(
            &format!("'{record}']"),
            &format!("'{record}', 'write-echo-if:{}']", marker.display()),
        )
        .replace("timeout_ms = 1000", "timeout_ms = 10000");
    home.write("etc/config.toml", &format!("{config}idle_seconds = 1\n"));
    let script = Script::new([
        Play::calls(&[("mcp__probe__echo", r#"{"text":"a"}"#)]),
        Play::Says("好了。"),
    ]);
    let core = configured(&home, &script);
    core.start_extensions();
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    until_count(&path, "tools/list", 1).await;
    until_state(&mut client, "dormant").await;
    std::fs::write(marker, "").unwrap();
    let session = open(&mut client).await;
    client.say("s1", &session, "调一次。").await;
    home.until_turns(&session, 1).await;
    let done = results(&home, &session);
    assert_eq!(done.len(), 1);
    assert!(done[0].2);
    assert_eq!(read(&path).matches("tools/list").count(), 2);
    assert!(!read(&path).contains("tools/call"));
    core.stop_extensions().await;
}

#[tokio::test]
async fn stdio_mcp_does_not_sleep_during_a_call() {
    let home = Home::new();
    let (path, record) = recording(&home, "probe");
    let config = mine(&record).replace("timeout_ms = 1000", "timeout_ms = 4000");
    home.write("etc/config.toml", &format!("{config}idle_seconds = 1\n"));
    let script = Script::new([
        Play::calls(&[("mcp__probe__slow", "{}")]),
        Play::Says("好了。"),
    ]);
    let core = configured(&home, &script);
    core.start_extensions();
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    until_state(&mut client, "running").await;
    let session = open(&mut client).await;
    client.say("s1", &session, "调一次。").await;
    until_count(&path, "tools/call", 1).await;
    tokio::time::sleep(std::time::Duration::from_millis(1250)).await;
    assert_eq!(listed(&mut client, "probe").await["state"], "running");
    assert!(!read(&path).contains("eof"));
    home.until_turns(&session, 1).await;
    let done = results(&home, &session);
    assert_eq!(done.len(), 1);
    assert!(done[0].1.contains("did not answer within 4 seconds"));
    until_state(&mut client, "dormant").await;
    core.stop_extensions().await;
}

async fn until_state(client: &mut Client, state: &str) {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        if listed(client, "probe").await["state"] == state {
            return;
        }
        assert!(tokio::time::Instant::now() < deadline, "等不到 {state}");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// 等到 `path` 里 `needle` 出现 `count` 次：最多 60 秒。
async fn until_count(path: &std::path::Path, needle: &str, count: usize) {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(60);
    while read(path).matches(needle).count() < count {
        assert!(
            tokio::time::Instant::now() < deadline,
            "等不到 {count} 次 {needle}：{}",
            read(path)
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}
