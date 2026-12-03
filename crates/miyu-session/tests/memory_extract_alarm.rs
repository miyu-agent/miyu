//! 撤掉的抽取闹钟当场取消（施工 IDLE-1，`internal/blueprint/memory.md` 第六条第 1 款）：会话忙闲来回多次，睡着的闹钟只有一个。
//! 原来撤掉只把代号加一，会话每从忙到闲一次就多挂一个睡 `memory.extract_idle`（出厂 30 分钟）的任务，响了才因为代号对不上被
//! 丢掉。

use std::time::Duration;

use miyu_http::testkit::Server;
use miyu_session::testkit::{Play, Script};

use crate::support::extracting::*;
use crate::support::meaning::{catalog, chat};
use crate::support::*;

/// 这个运行时上活着的任务数，等它不再变（这一批送完、闹钟上好）再交。
async fn settled_tasks() -> usize {
    let metrics = tokio::runtime::Handle::current().metrics();
    let mut last = metrics.num_alive_tasks();
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let now = metrics.num_alive_tasks();
        if now == last {
            return now;
        }
        last = now;
    }
    last
}

#[tokio::test]
async fn busy_and_idle_again_and_again_leaves_one_alarm_sleeping() {
    let server = Server::start(vec![every_turn("用户在聊天")]).await;
    let mut home = Home::new();
    // 闲一小时才抽：测试里闹钟一直睡着。
    organizer_busy(&mut home, &server, "", None);
    let script = Script::new((0..8).map(|_| Play::Says("好。")));
    let handle = home
        .create_full(
            &script,
            &catalog(&home),
            Opening::default(),
            Lines::default(),
        )
        .await;
    chat(&home, &handle, 1, "第一句").await;
    chat(&home, &handle, 2, "第二句").await;
    let before = settled_tasks().await;
    for turn in 3..=8 {
        chat(&home, &handle, turn, &format!("第{turn}句")).await;
    }
    let after = settled_tasks().await;
    // 原来每一轮多一个，六轮多六个；留一个的余地给别的偶尔晚收的任务。
    assert!(
        after <= before + 1,
        "忙闲来回六次，睡着的闹钟不该越攒越多：{before} → {after}"
    );
    stop(&handle).await;
}
