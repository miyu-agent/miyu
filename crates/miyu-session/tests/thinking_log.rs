//! 发回去的思考被拒、记下不再回传，运行日志记一行（施工 AN-1，`internal/blueprint/session/actor.md`「运行日志」）：假服务器说
//! Anthropic 的写法，第二轮发回去的思考被拒一次；一行 `INFO thinking dropped`，带会话、请求、端点、模型、驱动、去掉了几块，
//! 不带签名、思考的字、供应商的原话。
//!
//! 只有这一个测试，自己一个进程（同 `forged_log.rs`）。

mod support;

use miyu_http::testkit::Server;
use miyu_kernel::event::Body;
use miyu_log::{LevelFilter, Memory};
use support::routing::thinking::{bound, first_turn, served, thought, titled, turn};
use support::{Home, stop};

#[tokio::test]
async fn a_dropped_thinking_is_logged_without_what_it_said() {
    let memory = Memory::new();
    let _listening = tracing::subscriber::set_default(miyu_log::subscriber(
        memory.clone(),
        LevelFilter::INFO,
        None,
    ));
    let mut home = Home::new();
    let server = Server::start(vec![
        thought("SIG-ONE", "答一"),
        titled(),
        bound(),
        thought("SIG-TWO", "答二"),
    ])
    .await;
    let routes = served(&mut home, &server);
    let handle = home.create(&routes).await;
    first_turn(&handle, "一").await;
    turn(&handle, "cmd-2", "二").await;
    stop(&handle).await;
    let seen = home
        .log(handle.id())
        .iter()
        .find_map(|event| match &event.body {
            Body::ModelCalled(called) if called.thinking_dropped.is_some() => Some(called.seen),
            _ => None,
        })
        .expect("记下了");
    let s = handle.id().as_str().to_string();
    let lines = memory.lines();
    let line = format!(
        "INFO  session  {s} thinking dropped seen={} endpoint=claude model=m driver=anthropic blocks=1",
        seen.get()
    );
    let found = lines
        .iter()
        .any(|logged| logged.splitn(3, ' ').nth(2) == Some(line.as_str()));
    assert!(found, "{lines:#?}");
    for secret in ["SIG-ONE", "想一想", "bound to a different conversation"] {
        assert!(
            lines.iter().all(|logged| !logged.contains(secret)),
            "{secret}"
        );
    }
}
