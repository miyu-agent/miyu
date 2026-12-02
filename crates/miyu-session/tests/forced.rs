//! 平常不强制写盘（施工 IO-1，`internal/blueprint/session/actor.md` 第 5 条第 1 款）：造会话、一轮里三次工具调用跑完、停下，
//! 会话目录里一次都没有强制写盘。原来造会话、每一条带工具调用的回复、一轮收尾都要同步会话日志。
//!
//! blob 也不再先于引用它的事件强制写盘：断电以后日志里引用的 blob 可能没了。载入只取策略快照（它照旧强制写盘），别的
//! 引用的 blob 没了的会话照样载入、接着用。同样设置的第二个会话存的快照已经在了，照旧强制写一遍、造得出来（施工 WIN-7）。

use std::sync::Arc;

use miyu_kernel::event::Body;
use miyu_kernel::id::ContentHash;
use miyu_kernel::tool::Access;
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_store::blob::Blobs;
use miyu_store::testkit::forced_under;
use miyu_tool::testkit::{Act, Fake};
use miyu_tool::{Catalog, Tool};

use crate::support::*;

#[tokio::test]
async fn a_turn_with_tool_calls_forces_nothing_in_the_session() {
    let home = Home::new();
    let echo = Fake::new("echo", Access::Read, Act::Echo);
    let catalog = Catalog::new([Arc::clone(&echo) as Arc<dyn Tool>]).expect("都合写法");
    let script = Script::new([
        Play::calls(&[("echo", r#"{"n":1}"#)]),
        Play::calls(&[("echo", r#"{"n":2}"#)]),
        Play::calls(&[("echo", r#"{"n":3}"#)]),
        Play::Says("好。"),
    ]);
    let handle = home.create_with(&script, &catalog).await;
    let mut pushes = watch(&handle).await;
    ask(&handle, "cmd-1", say("hi")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    stop(&handle).await;
    assert_eq!(echo.calls().len(), 3, "三次调用都跑了");
    let dir = home.root.session_dir(handle.id());
    assert_eq!(forced_under(&dir), 0, "会话目录里一次都没强制写盘");
    assert!(home.log(handle.id()).len() > 10, "都写进了日志");
}

#[tokio::test]
async fn a_session_whose_picture_was_lost_still_loads_and_goes_on() {
    // 工具交回的图存成 blob、结果里引用它；断电时系统还没把 blob 写到盘上，日志里的那一行却在。
    let home = Home::new();
    let look = Fake::new("look", Access::Read, Act::Shows(b"fake png bytes"));
    let catalog = Catalog::new([Arc::clone(&look) as Arc<dyn Tool>]).expect("都合写法");
    let script = Script::new([Play::calls(&[("look", "{}")]), Play::Says("看到了。")]);
    let handle = home.create_with(&script, &catalog).await;
    let mut pushes = watch(&handle).await;
    ask(&handle, "cmd-1", say("看看")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    let session = handle.id().clone();
    stop(&handle).await;
    let blobs = Blobs::new(home.root.blobs());
    std::fs::remove_file(blobs.path(&ContentHash::of(b"fake png bytes"))).expect("删得掉");
    let again = Script::new([Play::Says("还在。")]);
    let loaded = home.load_with(&session, &again, &catalog).await;
    let mut pushes = watch(&loaded).await;
    ask(&loaded, "cmd-2", say("接着说"))
        .await
        .expect("载入了、在跑");
    until_turn_ends(&mut pushes).await;
    assert_eq!(again.requests().len(), 1, "接着发了请求");
}

#[tokio::test]
async fn a_second_session_with_the_same_settings_is_created_on_the_same_snapshot() {
    // 同样的设置拼出来的策略快照一个字节不差，第二个会话存它时它已经在了，照旧强制写一遍（`put_durable`）。Windows 上原来
    // 只读打开去同步，报拒绝访问，第二个会话造不出来（施工 WIN-7，改前 Windows 上红）。
    let home = Home::new();
    let first = home.create(&Script::new([])).await;
    let second = home.create(&Script::new([])).await;
    let policy = |handle: &Handle| {
        let log = home.log(handle.id());
        let Body::SessionCreated(created) = &log[0].body else {
            panic!("第 1 条是造会话");
        };
        created.policy.clone()
    };
    let snapshot = policy(&first);
    assert_eq!(policy(&second), snapshot, "两个会话是同一份快照");
    let path = Blobs::new(home.root.blobs()).path(&snapshot);
    assert_eq!(forced_under(&path), 2, "每造一个都强制写了一遍快照");
    stop(&first).await;
    stop(&second).await;
}
