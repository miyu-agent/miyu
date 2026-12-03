//! 只停、只起扩展的进程（施工 EX-9，`internal/blueprint/extensions.md`「对外的样子」「怎么走」第 10 条）：`extension.stop`
//! 停了进程、开关照旧开着，包和它的命令都在；这次运行里崩溃重启、装卸升级都不再拉起它，`extension.start` 才拉起；停用着的
//! `start` 拒绝 `extension_off`；扩展自己调不了；卸掉再装回来、换一个核心都照开关拉起。软件包列表上停了的是 `stopped`、停用的是 `off`。

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use miyu_endpoint::extensions::Timing;
use miyu_session::testkit::Script;
use miyu_tool::Catalog;

use crate::support::extensions::*;
use crate::support::*;

/// `package.list` 里编号是 `id` 的那一项。
async fn listed(client: &mut Client, id: &str) -> Value {
    let reply = client.call("l", "package.list", json!({})).await;
    reply["result"]["packages"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["package"] == id))
        .cloned()
        .unwrap_or_else(|| panic!("没有 {id}：{reply}"))
}

/// 它拉起过几次：每次拉起往标准错误写一行 `up`。
fn launches(home: &Home, id: &str) -> usize {
    stderr(home, id)
        .lines()
        .filter(|line| *line == "up")
        .count()
}

/// 等到 `path` 里记下的有 `n` 行。
async fn lines(path: &Path, n: usize) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while read(path).lines().count() < n {
        assert!(tokio::time::Instant::now() < deadline, "{}", read(path));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn stopping_keeps_the_package_on_and_starting_brings_it_back() {
    let home = Home::new();
    let program = Program::new();
    install(
        &home,
        "echo",
        &program.name(),
        "manual",
        &steps(&["err:up", "hello", "wait"]),
    );
    let core = core(&home, quick());
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    call(&mut client, "extension.enable", "echo").await;
    let first = until_state(&mut client, "echo", |one| one["state"] == "running").await;

    let stopped = call(&mut client, "extension.stop", "echo").await;
    assert_eq!(
        stopped["result"],
        json!({"package": "echo", "name": "回声", "start": "manual", "on": true, "state": "stopped",
               "failures": 0, "reason": "requested"}),
        "停了进程，开关照旧开着，没有标准错误那一格：{stopped}"
    );
    assert_eq!(
        read(&home.root.extensions_file()),
        "{\"version\":1,\"on\":{\"echo\":true}}\n",
        "开关的文件不动：包的命令照它认，照样在"
    );
    let item = listed(&mut client, "echo").await;
    assert_eq!(
        (&item["status"], &item["enabled"]),
        (&json!("stopped"), &json!(true)),
        "停了的不是停用：{item}"
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    let still = status(&mut client, "echo").await;
    assert_eq!(still["reason"], "requested", "没被拉起：{still}");
    assert_eq!(launches(&home, "echo"), 1, "{}", stderr(&home, "echo"));
    let again = call(&mut client, "extension.stop", "echo").await;
    assert_eq!(
        again["result"]["reason"], "requested",
        "停着的再停照收：{again}"
    );

    let started = call(&mut client, "extension.start", "echo").await;
    assert_eq!(started["result"]["on"], true, "{started}");
    let second = until_state(&mut client, "echo", |one| {
        one["state"] == "running" && one["pid"] != first["pid"]
    })
    .await;
    let twice = call(&mut client, "extension.start", "echo").await;
    assert_eq!(
        twice["result"]["pid"], second["pid"],
        "在跑的再起不动：{twice}"
    );
    assert_eq!(launches(&home, "echo"), 2, "{}", stderr(&home, "echo"));
    assert_eq!(listed(&mut client, "echo").await["status"], "running");

    // 停用才是停用：列表上 `off`，再起拒绝 `extension_off`、带上包的编号，再停照收、什么都不动。
    call(&mut client, "extension.disable", "echo").await;
    let item = listed(&mut client, "echo").await;
    assert_eq!(
        (&item["status"], &item["enabled"]),
        (&json!("off"), &json!(false)),
        "{item}"
    );
    let refused = call(&mut client, "extension.start", "echo").await;
    assert_eq!(
        refused["error"]["data"],
        json!({"reason": "extension_off", "package": "echo"}),
        "{refused}"
    );
    let off = call(&mut client, "extension.stop", "echo").await;
    assert_eq!(
        (&off["result"]["state"], &off["result"]["on"]),
        (&json!("off"), &json!(false)),
        "{off}"
    );
    assert_eq!(
        read(&home.root.extensions_file()),
        "{\"version\":1,\"on\":{\"echo\":false}}\n"
    );
    // 停过再开：开就是拉起。
    call(&mut client, "extension.enable", "echo").await;
    until_state(&mut client, "echo", |one| one["state"] == "running").await;
    core.stop_extensions().await;
}

#[tokio::test]
async fn a_crashing_one_stopped_while_it_waits_is_not_brought_back() {
    let home = Home::new();
    let program = Program::new();
    install(
        &home,
        "echo",
        &program.name(),
        "manual",
        &steps(&["err:up", "hello", "exit:3"]),
    );
    // 退避放长：停的时候它正等着再拉起。
    let slow = Timing {
        backoff: Duration::from_millis(400),
        longest: Duration::from_millis(400),
        ..quick()
    };
    let core = core(&home, slow);
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    call(&mut client, "extension.enable", "echo").await;
    until_state(&mut client, "echo", |one| one["state"] == "waiting").await;
    let stopped = call(&mut client, "extension.stop", "echo").await;
    assert_eq!(stopped["result"]["reason"], "requested", "{stopped}");
    let seen = launches(&home, "echo");
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(launches(&home, "echo"), seen, "{}", stderr(&home, "echo"));
    let still = status(&mut client, "echo").await;
    assert_eq!(
        (&still["state"], &still["reason"]),
        (&json!("stopped"), &json!("requested")),
        "{still}"
    );
    drop(client);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while !core.idle().await {
        assert!(tokio::time::Instant::now() < deadline, "停了的不拦着空闲");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn an_upgrade_leaves_a_stopped_one_stopped() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "xup");
    let written = home.root.packages().join("xup/package.toml");
    let source = home.work.join("xup");
    install(
        &home,
        "xup",
        &program.name(),
        "always",
        &steps(&[&step, "hello", "serve"]),
    );
    std::fs::rename(written.parent().expect("在包目录里"), &source).expect("挪得动");
    let core = Arc::new(
        home.core_full(&Script::new([]), Catalog::default(), None, TOKEN)
            .with_extension_timing(quick()),
    );
    core.start_extensions();
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    let reply = client
        .call("i1", "package.install", json!({"path": source}))
        .await;
    assert_eq!(reply["result"]["package"], "xup", "{reply}");
    lines(&path, 2).await;
    until_state(&mut client, "xup", |one| one["state"] == "running").await;
    call(&mut client, "extension.stop", "xup").await;

    install(
        &home,
        "xup",
        &program.name(),
        "always",
        &steps(&[&step, "hello", "err:v2", "serve"]),
    );
    std::fs::rename(&written, source.join("package.toml")).expect("挪得动");
    let reply = client
        .call("i2", "package.install", json!({"path": source}))
        .await;
    assert_eq!(reply["result"]["package"], "xup", "{reply}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        read(&path).lines().count(),
        2,
        "升级了也不拉起：{}",
        read(&path)
    );
    let still = status(&mut client, "xup").await;
    assert_eq!(still["reason"], "requested", "{still}");

    call(&mut client, "extension.start", "xup").await;
    lines(&path, 4).await;
    until_state(&mut client, "xup", |one| one["state"] == "running").await;

    // 卸成了，叫停的记号跟着忘掉：装回来照开关拉起。
    call(&mut client, "extension.stop", "xup").await;
    let removed = call(&mut client, "package.remove", "xup").await;
    assert!(removed.get("result").is_some(), "{removed}");
    let reply = client
        .call("i3", "package.install", json!({"path": source}))
        .await;
    assert_eq!(reply["result"]["package"], "xup", "{reply}");
    lines(&path, 6).await;
    until_state(&mut client, "xup", |one| one["state"] == "running").await;
    core.stop_extensions().await;
}

#[tokio::test]
async fn a_new_core_follows_the_switch_again() {
    let home = Home::new();
    let program = Program::new();
    install(
        &home,
        "auto",
        &program.name(),
        "always",
        &steps(&["err:up", "hello", "wait"]),
    );
    let first = core(&home, quick());
    let mut client = Client::connect(Arc::clone(&first));
    client.hello().await;
    until_state(&mut client, "auto", |one| one["state"] == "running").await;
    let stopped = call(&mut client, "extension.stop", "auto").await;
    assert_eq!(stopped["result"]["reason"], "requested", "{stopped}");
    drop(client);
    first.stop_extensions().await;
    assert_eq!(launches(&home, "auto"), 1);

    let second = core(&home, quick());
    let mut client = Client::connect(Arc::clone(&second));
    client.hello().await;
    let running = until_state(&mut client, "auto", |one| one["state"] == "running").await;
    assert_eq!(running["on"], true, "{running}");
    assert_eq!(launches(&home, "auto"), 2, "{}", stderr(&home, "auto"));
    second.stop_extensions().await;
}

#[tokio::test]
async fn an_extension_cannot_stop_or_start_one() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "self");
    install(
        &home,
        "self",
        &program.name(),
        "always",
        &steps(&[
            &step,
            "hello",
            r#"ask:extension.stop:{"package":"self"}"#,
            r#"ask:extension.start:{"package":"self"}"#,
            "wait",
        ]),
    );
    let core = core(&home, quick());
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    lines(&path, 4).await;
    let recorded = read(&path);
    for line in recorded.lines().skip(2) {
        let reply: Value = serde_json::from_str(line).expect("回应是 JSON");
        assert_eq!(reply["error"]["data"]["reason"], "local_only", "{reply}");
    }
    let running = status(&mut client, "self").await;
    assert_eq!(running["state"], "running", "{running}");
    let by_hand = call(&mut client, "extension.stop", "self").await;
    assert_eq!(
        by_hand["result"]["reason"], "requested",
        "人的头停得了：{by_hand}"
    );
    core.stop_extensions().await;
}
