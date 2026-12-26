//! 混合压缩（施工 CT-5，`internal/blueprint/compaction.md` 第十六条第 8 条）以前造的会话：快照里没有它的字和数。载入时补上，下一个
//! 回合开始记一条换快照；请求前面那一截一个字节没变；压缩写的是清单，不请求模型，载入以后头一下就手动压缩的也是。

use miyu_kernel::event::{Body, ContextCompacted, Event};
use miyu_kernel::id::SessionId;
use miyu_kernel::request::Request;
use miyu_kernel::session::Command;
use miyu_policy::Snapshot;
use miyu_session::testkit::{Play, Script};
use miyu_store::blob::Blobs;

use crate::support::*;

/// 一个以前造的会话：说过一轮（二十万个字母），快照里没有混合压缩的字和数。交回它的编号和那一次的请求。
async fn old_session(home: &Home) -> (SessionId, Request) {
    let first = Script::new([Play::Says("好。")])
        .window(1_000_000)
        .reports(60_000);
    let handle = home.create(&first).await;
    let session = handle.id().clone();
    let mut pushes = watch(&handle).await;
    let long = "x".repeat(200_000);
    ask(&handle, "m1", say(&long)).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    drop(pushes);
    stop(&handle).await;
    let before = first.requests()[0].1.clone();

    // 拿掉混合压缩的字和数，就是以前造的快照。
    let blobs = Blobs::new(home.root.blobs());
    let log = home.log(&session);
    let Body::SessionCreated(created) = &log[0].body else {
        panic!("第 1 条应该是造会话：{:?}", log[0]);
    };
    let bytes = blobs.get(&created.policy).expect("快照在 blob 里");
    let mut old = Snapshot::from_bytes(&bytes).expect("读得懂");
    old.compaction.as_mut().expect("出厂的有").outline = None;
    old.core.compaction.as_mut().expect("出厂的有").outline = None;
    assert!(old.lacks_outline());
    let old_hash = blobs.put(&old.to_bytes()).expect("存得进");
    let dir = home.root.session_dir(&session);
    let (segment, content) = std::fs::read_dir(&dir)
        .expect("读得了")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter_map(|path| Some((path.clone(), std::fs::read_to_string(&path).ok()?)))
        .find(|(_, content)| content.contains(&created.policy.to_string()))
        .expect("找得到造会话那一段");
    std::fs::write(
        &segment,
        content.replacen(&created.policy.to_string(), &old_hash.to_string(), 1),
    )
    .expect("写得进");

    (session, before)
}

/// 日志里换过几次快照，和那一次压缩。
fn told(log: &[Event]) -> (usize, ContextCompacted) {
    let swaps = log
        .iter()
        .filter(|event| matches!(&event.body, Body::PolicyChanged(it) if it.policy.is_some()))
        .count();
    let compacted = log
        .iter()
        .find_map(|event| match &event.body {
            Body::ContextCompacted(it) => Some((**it).clone()),
            _ => None,
        })
        .expect("压缩了");
    (swaps, compacted)
}

#[tokio::test]
async fn an_old_session_compacted_right_after_loading_gets_the_outline_too() {
    let home = Home::new();
    let (session, _) = old_session(&home).await;
    let script = Script::new([Play::Says("在。"), Play::Says("还在。")])
        .window(1_000_000)
        .reports(60_000);
    let handle = home.load(&session, &script).await;
    let mut pushes = watch(&handle).await;
    let compact = Command::Compact { instructions: None };
    ask(&handle, "c1", compact).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    assert_eq!(script.requests().len(), 0, "压缩没有请求模型");
    ask(&handle, "m2", say("接着说")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    drop(pushes);
    stop(&handle).await;
    let (swaps, compacted) = told(&home.log(&session));
    assert_eq!(swaps, 1, "下一轮记下来");
    assert!(compacted.outline.is_some(), "写的是清单");
    // 停了再载入：检查点一个字节不变。
    let handle = home.load(&session, &script).await;
    let mut pushes = watch(&handle).await;
    ask(&handle, "m3", say("再说")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    stop(&handle).await;
    let asked = script.requests();
    assert_eq!(asked[0].1.messages[0], asked[1].1.messages[0]);
}

#[tokio::test]
async fn an_old_session_gets_the_outline_on_its_next_turn_with_the_same_prefix() {
    let home = Home::new();
    let (session, before) = old_session(&home).await;

    let second = Script::new([Play::Says("还在。"), Play::Says("在。")])
        .window(1_000_000)
        .reports(60_000);
    let handle = home.load(&session, &second).await;
    let mut pushes = watch(&handle).await;
    ask(&handle, "m2", say("还在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    let compact = Command::Compact { instructions: None };
    ask(&handle, "c1", compact).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    ask(&handle, "m3", say("接着说")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    stop(&handle).await;

    let asked = second.requests();
    assert_eq!(asked.len(), 2, "压缩没有请求模型：{}", asked.len());
    let after = &asked[0].1;
    assert_eq!(after.system, before.system);
    assert_eq!(
        serde_json::to_string(&after.tools).expect("写得成"),
        serde_json::to_string(&before.tools).expect("写得成"),
    );
    assert_eq!(
        after.messages[..before.messages.len()],
        before.messages[..],
        "补上的不进请求，前面那一截没变"
    );
    let (swaps, compacted) = told(&home.log(&session));
    assert_eq!(swaps, 1, "只补一次");
    assert!(compacted.outline.is_some(), "写的是清单");
    assert!(compacted.summary.contains(" user\nxxx"), "人的话是原文");
}
