//! macOS 上核心让系统的分配器省着用内存（施工 LW-42，`internal/blueprint/heap.md`「省着用的分配器」）：直接运行 `miyu core`
//! （没带着那一项的）重新执行自己带上，起来那一行 `heap tuned` 记 `thrifty=true`；人用 `!` 跑的命令拿到的环境里没有那一项和
//! 记号。人自己设了 `MallocSpaceEfficient` 的照人的：不加、`thrifty=false`，命令拿到人设的值。别的平台什么都不带，`thrifty=false`。

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::json;

use crate::crash::Rpc;
use crate::support::grab::appears;
use crate::support::{Home, within};
use miyu_ipc::connect_or_start;

/// 三个名字：设的那一项、记号（`miyu_heap::launch::thrifty`），和 LiteMiyu2 设、这里不设的 `MallocMaxMagazines`。
const NAMES: [&str; 3] = [
    "MallocSpaceEfficient",
    "MallocMaxMagazines",
    "MIYU_THRIFTY_MALLOC",
];

/// 拉起核心（运行日志开到 DEBUG），用 `!` 跑一次 `env`，交回 `heap tuned` 那一行和命令看到的这三个名字的那几行。
async fn run(home: &Home, core: impl FnOnce() -> Command) -> (String, Vec<String>) {
    let (connection, token) = within("拉起", connect_or_start(&home.root, core))
        .await
        .expect("拉得起");
    let work = home.dir.join("work");
    std::fs::create_dir_all(&work).expect("建得了工作目录");
    let mut rpc = Rpc::over(connection);
    let hello = json!({"protocol": [1, 1], "head": {"kind": "test", "version": "0.0.0"},
        "caps": {"input": false}, "token": token});
    rpc.call("lw42-hello", "hello", hello).await;
    let created = rpc
        .call(
            "lw42-create",
            "session.create",
            json!({"cwd": work.to_string_lossy()}),
        )
        .await;
    let session = created["session"].as_str().expect("有编号").to_string();
    let text = format!(
        "env > '{dir}/env.out'; echo $? > '{dir}/env.code'",
        dir = work.display()
    );
    rpc.call(
        "lw42-send",
        "session.send",
        json!({"session": session, "text": text, "shell": true}),
    )
    .await;
    assert!(
        appears(&work.join("env.code"), Duration::from_secs(30)).await,
        "命令没跑完：{}",
        home.core_log()
    );
    drop(rpc);
    home.until_stopped().await;
    let tuned = home
        .core_log()
        .lines()
        .find(|line| line.contains("heap tuned"))
        .expect("记了 heap tuned")
        .to_string();
    (tuned, seen(&work.join("env.out")))
}

/// 命令看到的环境里这三个名字的那几行，照先后排好。
fn seen(file: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(file).expect("命令写了输出");
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| {
            NAMES
                .iter()
                .any(|name| line.starts_with(&format!("{name}=")))
        })
        .map(str::to_string)
        .collect();
    lines.sort();
    lines
}

/// 拉起核心的命令：运行日志开到 DEBUG，三个名字都不带（测试程序自己的环境里有也不传）。
fn plain(home: &Home) -> Command {
    let mut core = home.core();
    core.env("MIYU_LOG", "debug");
    for name in NAMES {
        core.env_remove(name);
    }
    core
}

#[tokio::test]
async fn a_core_run_directly_comes_up_thrifty_and_its_commands_do_not_inherit_it() {
    let home = Home::new();
    let (tuned, seen) = run(&home, || plain(&home)).await;
    let want = format!("thrifty={}", cfg!(target_os = "macos"));
    assert!(tuned.contains(&want), "要 {want}：{tuned}");
    assert!(seen.is_empty(), "命令不带分配器那一项和记号：{seen:?}");
}

#[tokio::test]
async fn a_setting_the_person_made_is_left_alone() {
    let home = Home::new();
    let (tuned, seen) = run(&home, || {
        let mut core = plain(&home);
        core.env("MallocSpaceEfficient", "0");
        core
    })
    .await;
    assert!(
        tuned.contains("thrifty=false"),
        "人设了的不重新执行：{tuned}"
    );
    assert_eq!(seen, ["MallocSpaceEfficient=0"], "人设的那一项照传");
}
