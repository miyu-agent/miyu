//! 慢请求不压住同一条连接（施工 CB-1，`internal/blueprint/protocol.md`「一个连接」第 1 条）：同一条连接上先发一个要等的
//! （对上千篇、没建过索引的库带 `wait: true` 列库），紧跟着发一个快的，快的先回来；慢的随后照 `id` 回来、数是补完的。
//! 只断言谁先到，不计时。

use std::sync::Arc;

use serde_json::{Value, json};

use miyu_session::testkit::Script;
use miyu_tool::Catalog;

use crate::support::*;

/// 一个没建过索引的库 `notes`，`n` 篇。
fn stale_base(home: &Home, n: usize) {
    let notes = home.root.knowledge().join("notes");
    std::fs::create_dir_all(&notes).expect("建得了");
    for i in 0..n {
        std::fs::write(
            notes.join(format!("d{i}.md")),
            format!("# 笔记 {i}\n\n团子是一只橘猫，每天在窗台上晒太阳。\n"),
        )
        .expect("写得进");
    }
}

/// 发出 `slow`，紧跟着发 `quick`，交回两条回应先后到的编号和慢的那条回应。
async fn race(client: &mut Client, slow: Value, quick: Value) -> (Vec<String>, Value) {
    client.line(&slow.to_string()).await;
    client.line(&quick.to_string()).await;
    let (mut order, mut slow_answer) = (Vec::new(), Value::Null);
    while order.len() < 2 {
        let next: Value = client.next().await.expect("没断开");
        let Some(id) = next["id"].as_str() else {
            continue;
        };
        if id == slow["id"] {
            slow_answer = next.clone();
        }
        order.push(id.to_string());
    }
    (order, slow_answer)
}

#[tokio::test]
async fn a_waiting_list_does_not_hold_up_a_quick_request_behind_it() {
    let home = Home::new();
    stale_base(&home, 1500);
    let core = home.core_full(&Script::new([]), Catalog::default(), None, TOKEN);
    let mut client = Client::connect(Arc::new(core));
    client.hello().await;

    let slow =
        json!({"jsonrpc": "2.0", "id": "slow", "method": "kb.list", "params": {"wait": true}});
    let quick = json!({"jsonrpc": "2.0", "id": "quick", "method": "secret.list", "params": {}});
    let (order, listed) = race(&mut client, slow, quick).await;
    assert_eq!(order, ["quick", "slow"], "快的先回来：{listed}");
    let base = &listed["result"]["bases"][0];
    assert_eq!(base["documents"], json!(1500), "慢的照样补完再回：{listed}");
    assert_eq!(base["indexing"], json!(false), "{listed}");
}

#[tokio::test]
async fn a_reindex_does_not_hold_up_a_quick_request_behind_it() {
    let home = Home::new();
    stale_base(&home, 1500);
    let core = home.core_full(&Script::new([]), Catalog::default(), None, TOKEN);
    let mut client = Client::connect(Arc::new(core));
    client.hello().await;

    let slow =
        json!({"jsonrpc": "2.0", "id": "slow", "method": "kb.reindex", "params": {"kb": "notes"}});
    let quick = json!({"jsonrpc": "2.0", "id": "quick", "method": "secret.list", "params": {}});
    let (order, rebuilt) = race(&mut client, slow, quick).await;
    assert_eq!(order, ["quick", "slow"], "快的先回来：{rebuilt}");
    assert_eq!(rebuilt["result"]["documents"], json!(1500), "{rebuilt}");
}
