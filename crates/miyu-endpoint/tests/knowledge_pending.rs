//! 列库不等补（过期库太多时列表卡几秒的那一处，协议面）：`kb.list` 立刻回（数是补之前的、`indexing`
//! 带真），后台补完推 `kb.indexed`、下一回列出来就对。确定性的顺序：先断言第一回的数还是补之前的
//! （要等它补完也不会变——除非后台已经补完，所以先关上后台那一趟的闸？这里用足够大的文档让后台
//! 补不完一趟的时间：三千篇，第一回列库时后台还在补）。不断言耗时，只断言顺序和结果。

use std::sync::Arc;

use serde_json::{Value, json};

use miyu_session::testkit::Script;
use miyu_tool::Catalog;

use crate::support::*;

async fn client(home: &Home) -> Client {
    let core = home.core_full(&Script::new([]), Catalog::default(), None, TOKEN);
    let mut client = Client::connect(Arc::new(core));
    client.hello().await;
    client
}

/// 一直读，直到 `kb.indexed` 和编号 `id` 的回应都到了（同 knowledge_progress 那一套，推送和回应谁先到不一定）。
async fn until_indexed(client: &mut Client, id: &str) -> Value {
    let mut answer = None;
    loop {
        let next: Value = client.next().await.expect("没断开");
        if next["id"] == id {
            answer = Some(next);
            continue;
        }
        if next["method"] == "kb.indexed" {
            assert_eq!(next["params"]["kb"], "notes", "{next}");
            if let Some(answer) = answer.take() {
                return answer;
            }
        }
    }
}

#[tokio::test]
async fn a_stale_list_answers_fast_and_the_background_finishes_it() {
    let home = Home::new();
    let notes = home.root.knowledge().join("notes");
    std::fs::create_dir_all(&notes).expect("建得了");
    // 三千篇：后台补一趟要几百毫秒以上，第一回 `kb.list` 的回应在它之前就到（断言顺序，不计时）。
    for n in 0..3000 {
        std::fs::write(
            notes.join(format!("d{n}.md")),
            format!("# 笔记 {n}\n\n团子是一只橘猫，每天在窗台上晒太阳。\n"),
        )
        .expect("写得进");
    }
    let mut client = client(&home).await;
    // 先订进度：后台补完的 `kb.indexed` 推到这一头。
    client.call("s", "subscribe", json!({"stream": "kb"})).await;

    let request = json!({"jsonrpc": "2.0", "id": "l1", "method": "kb.list", "params": {}});
    client.line(&request.to_string()).await;
    let first = until_indexed(&mut client, "l1").await;
    let base = &first["result"]["bases"][0];
    assert_eq!(base["id"], "notes", "{first}");
    assert_eq!(base["chunks"], json!(0), "补之前的数：{first}");
    assert_eq!(
        base["indexing"],
        json!(true),
        "要补的带在建（排队等后台的也算在建）：{first}"
    );

    let listed = client.call("l2", "kb.list", json!({})).await;
    let base = &listed["result"]["bases"][0];
    assert_eq!(base["documents"], json!(3000), "补完了数就对：{listed}");
    assert_eq!(base["indexing"], json!(false), "{listed}");

    client
        .call("u", "unsubscribe", json!({"stream": "kb"}))
        .await;
}

#[tokio::test]
async fn documents_for_a_stale_base_answer_without_waiting() {
    let home = Home::new();
    let notes = home.root.knowledge().join("notes");
    std::fs::create_dir_all(&notes).expect("建得了");
    for n in 0..2000 {
        std::fs::write(
            notes.join(format!("d{n}.md")),
            format!("# 笔记 {n}\n\n团子。\n"),
        )
        .expect("写得进");
    }
    let mut client = client(&home).await;
    let listed = client
        .call("d1", "kb.documents", json!({"kb": "notes"}))
        .await;
    let documents = listed["result"]["documents"].as_array().expect("一串");
    assert_eq!(documents.len(), 2000, "目录照样列全：{listed}");
    assert_eq!(
        documents[0]["chunks"],
        json!(0),
        "块数还是补之前的：{listed}"
    );
}

#[tokio::test]
async fn a_search_on_a_stale_base_answers_from_the_index_and_says_partial() {
    // 施工 KB-1：搜也不等补。要补的多（几千篇）时照现有的索引搜、回应带 `partial`，补的活排后台；补完再搜就全了。
    let home = Home::new();
    let notes = home.root.knowledge().join("notes");
    std::fs::create_dir_all(&notes).expect("建得了");
    for n in 0..3000 {
        std::fs::write(
            notes.join(format!("d{n}.md")),
            format!("# 笔记 {n}\n\n团子是一只橘猫，每天在窗台上晒太阳。\n"),
        )
        .expect("写得进");
    }
    let mut client = client(&home).await;
    client.call("s", "subscribe", json!({"stream": "kb"})).await;

    let request =
        json!({"jsonrpc": "2.0", "id": "q1", "method": "kb.search", "params": {"query": "团子"}});
    client.line(&request.to_string()).await;
    let mut indexed = false;
    let first = loop {
        let next: Value = client.next().await.expect("没断开");
        if next["id"] == "q1" {
            break next;
        }
        indexed |= next["method"] == "kb.indexed";
    };
    assert_eq!(first["result"]["partial"], json!(true), "{first}");
    assert_eq!(
        first["result"]["hits"],
        json!([]),
        "照补之前的索引搜（还是空的）：{first}"
    );
    while !indexed {
        let next: Value = client.next().await.expect("没断开");
        indexed = next["method"] == "kb.indexed";
    }

    let again = client
        .call("q2", "kb.search", json!({"query": "团子"}))
        .await;
    assert!(again["result"].get("partial").is_none(), "{again}");
    assert_eq!(
        again["result"]["hits"].as_array().map(Vec::len),
        Some(10),
        "{again}"
    );
}
