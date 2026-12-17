//! blob 没了的附件换成一句话的运行日志（施工 BL-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款、运行日志那张表）：
//! 换了的请求记一行 `WARN missing blob replaced`，带会话编号、换掉的第一个 blob、一共几个，不带内容。
//!
//! 只有这一个测试，自己一个进程：`tracing` 的调用点第一次被碰到时记下谁在听，别的测试同时碰到，这里装的订阅者可能漏听
//! （和 `log.rs` 一样）。

mod support;

use miyu_http::testkit::Server;
use miyu_kernel::block::{Block, Image, Text};
use miyu_kernel::id::{ContentHash, MediaType};
use miyu_kernel::session::Command;
use miyu_log::{LevelFilter, Memory};
use support::routing::{hellos, served};
use support::{Home, ask, stop, until_turn_ends, watch};

#[tokio::test]
async fn replacing_a_missing_blob_writes_one_line_without_content() {
    let memory = Memory::new();
    let _listening = tracing::subscriber::set_default(miyu_log::subscriber(
        memory.clone(),
        LevelFilter::INFO,
        None,
    ));
    let mut home = Home::new();
    let server = Server::start(hellos(4)).await;
    let (routes, configs) = served(
        &server.base_url,
        serde_json::json!({}),
        "inputs = [\"text\", \"image\"]\n",
    );
    home.configs = configs;
    let handle = home.create(&routes).await;
    let mut pushes = watch(&handle).await;
    // 一张图，它的 blob 从没存过。
    let never = ContentHash::of(b"never stored");
    let blocks = vec![
        Block::Text(Text::new("看这张私密的图".to_string())),
        Block::Image(Image {
            blob: never.clone(),
            name: None,
            media_type: MediaType::parse("image/png").expect("合写法"),
            width: 1,
            height: 1,
            path: None,
        }),
    ];
    let send = Command::Send {
        blocks,
        urgent: false,
        venue: None,
    };
    ask(&handle, "cmd-1", send).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    stop(&handle).await;
    let lines = memory.lines();
    let s = handle.id().as_str();
    let line = format!("WARN  session  {s} missing blob replaced blob={never} count=1");
    assert!(lines.iter().any(|got| got.ends_with(&line)), "{lines:#?}");
    assert!(
        lines.iter().all(|got| !got.contains("私密")),
        "不带内容：{lines:#?}"
    );
}
