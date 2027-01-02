//! 扩展工具使用真实进程测试按需启动（施工 LL-2，蓝图 `extensions.md`「按需启动」）。

use std::sync::Arc;

use serde_json::json;

use miyu_kernel::event::Body;
use miyu_session::testkit::{Play, Script};

use crate::support::extensions::*;
use crate::support::*;

#[tokio::test]
async fn discovers_then_sleeps_and_wakes_from_cache() {
    let home = Home::new();
    let program = Program::new();
    let tool = |name: &str| {
        json!({"name":name, "description":"Ping.", "input_schema":{"type":"object"},
                                "access":"read", "venues":["local"]})
    };
    let tools = json!({"tools": [tool("ping"), tool("pong")]});
    let provide = format!("ask:provide:{tools}");
    install_providing(
        &home,
        "bridge",
        &program.name(),
        "always",
        &steps(&["err:up", "hello", &provide, "serve"]),
    );
    let text = read(&home.root.path().join("opt/bridge/package.toml"));
    home.write(
        "opt/bridge/package.toml",
        &format!("{text}idle_seconds = 1\n"),
    );

    let first = core(&home, quick());
    let mut client = Client::connect(Arc::clone(&first));
    client.hello().await;
    until_state(&mut client, "bridge", |one| one["state"] == "dormant").await;
    assert!(home.root.provide_cache("bridge").is_file());
    assert_eq!(stderr(&home, "bridge"), "up\n");
    first.stop_extensions().await;

    let script = Script::new([
        Play::calls(&[("ping", "{}"), ("pong", "{}")]),
        Play::Says("Done."),
        Play::calls(&[("ping", "{}")]),
        Play::Says("Done."),
    ]);
    let second = core_with_script(&home, quick(), &script);
    let mut client = Client::connect(Arc::clone(&second));
    client.hello().await;
    let state = until_state(&mut client, "bridge", |one| one["state"] == "dormant").await;
    assert_eq!(state["on"], true);
    assert_eq!(stderr(&home, "bridge"), "up\n");

    let session = client.create("new", "~").await;
    client.say("first", &session, "Ping.").await;
    home.until_turns(&session, 1).await;
    let successes = home.log(&session).iter().filter(|event| {
        matches!(&event.body, Body::ToolResult(result) if result.status == miyu_kernel::event::ToolStatus::Ok)
    }).count();
    assert_eq!(successes, 2);
    until_state(&mut client, "bridge", |one| one["state"] == "dormant").await;
    assert_eq!(stderr(&home, "bridge"), "up\n".repeat(2));

    call(&mut client, "extension.stop", "bridge").await;
    client.say("stopped", &session, "Ping again.").await;
    home.until_turns(&session, 2).await;
    assert_eq!(stderr(&home, "bridge"), "up\n".repeat(2));
    let stopped = until_state(&mut client, "bridge", |one| one["state"] == "stopped").await;
    assert_eq!(stopped["reason"], "requested");
    second.stop_extensions().await;
}

#[tokio::test]
async fn stale_cached_contract_is_rejected_after_wake() {
    let home = Home::new();
    let program = Program::new();
    let registered = |access| {
        json!({"tools": [{"name":"ping", "description":"Ping.",
        "input_schema":{"type":"object"}, "access":access, "venues":["local"]}]})
    };
    let provide = format!("ask:provide:{}", registered("execute"));
    let (recorded, step) = record(&home, "bridge");
    install_providing(
        &home,
        "bridge",
        &program.name(),
        "always",
        &steps(&[&step, "hello", &provide, "serve"]),
    );
    let text = read(&home.root.path().join("opt/bridge/package.toml"));
    home.write(
        "opt/bridge/package.toml",
        &format!("{text}idle_seconds = 1\n"),
    );
    let cache = home.root.provide_cache("bridge");
    std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
    std::fs::write(&cache, registered("read").to_string()).unwrap();

    let script = Script::new([Play::calls(&[("ping", "{}")]), Play::Says("Done.")]);
    let core = core_with_script(&home, quick(), &script);
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    until_state(&mut client, "bridge", |one| one["state"] == "dormant").await;
    let session = client.create("new", "~").await;
    client.say("first", &session, "Ping.").await;
    home.until_turns(&session, 1).await;
    assert!(home.log(&session).iter().any(|event| {
        matches!(&event.body, Body::ToolResult(result) if result.status == miyu_kernel::event::ToolStatus::Error)
    }));
    core.stop_extensions().await;
    assert!(!read(&recorded).contains(r#""method":"tool.call""#));
    let updated: serde_json::Value = serde_json::from_str(&read(&cache)).unwrap();
    assert_eq!(updated, registered("execute"));
}
