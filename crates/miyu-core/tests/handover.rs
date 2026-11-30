//! 新版的头来接管（施工 HO-1，`core.stop {"handover": true}`）：同人叫停的一样先停下在跑的会话（2026-11-30 项目主人定 D-1：
//! 直接打断、重启，跑到一半的回合记成重启了），原因记 `handover`，不留「人停的」记号：别的头断线以后照常重连、拉起新程序。

use std::sync::Arc;
use std::time::Duration;

use crate::support::{Head, Home, within};
use miyu_core::{Stopped, serve};
use miyu_kernel::event::{Body, EndReason};
use miyu_session::testkit::{Play, Script};

#[tokio::test]
async fn a_handover_stops_the_running_turn_without_leaving_the_stop_mark() {
    let home = Home::new();
    let opened = home.open();
    let core = home.core(Arc::new(Script::new([Play::Holds])), &opened.token);
    let idle = || Some(Duration::from_secs(600));
    let running = tokio::spawn(serve(opened.listener, core, idle, std::future::pending()));
    let mut head = Head::connect(&home.root).await;
    let session = head.create().await;
    head.say(&session, "在吗").await;
    let reply = head
        .call("s", "core.stop", serde_json::json!({"handover": true}))
        .await;
    assert_eq!(reply["result"], serde_json::json!({}), "先回应：{reply}");
    let stopped = within("接管以后停下", running).await.expect("没 panic");
    assert_eq!(stopped, Stopped::Handover);
    assert_eq!(stopped.as_str(), "handover", "运行日志记的原因");
    assert!(
        !home.root.run().join("stopped").exists(),
        "接管的不留人停的记号"
    );
    let ended = home
        .log(&session)
        .into_iter()
        .find_map(|event| match event.body {
            Body::TurnEnded(ended) => Some(ended.reason),
            _ => None,
        });
    assert_eq!(
        ended,
        Some(EndReason::Restarted),
        "跑到一半的回合记成重启了"
    );
}
