//! 历史里的图的 blob 没了（施工 BL-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款）：会话里人发过一张图，之后
//! 存处里那个文件被删了。下一轮照常发出去，图的位置是 `image-missing.txt` 那一句，回合成了；再下一轮那条消息的字节一样。
//! 改以前这两轮都报「编码要用的 blob … 取不出来」、什么都不发。

use crate::support::routing::{called, hellos, served};
use crate::support::{Home, ask, say, until_turn_ends, watch};
use miyu_http::testkit::Server;
use miyu_kernel::block::{Block, Image, Text};
use miyu_kernel::event::CallResult;
use miyu_kernel::id::MediaType;
use miyu_kernel::session::Command;
use miyu_store::blob::Blobs;

/// 出厂的那一句。
const GONE: &str = include_str!("../../../resources/core/drivers/image-missing.txt");

/// 请求体里人发图的那一条 user 消息。
fn first_user(body: &[u8]) -> serde_json::Value {
    let json: serde_json::Value = serde_json::from_slice(body).expect("请求是 JSON");
    json["messages"]
        .as_array()
        .expect("有消息")
        .iter()
        .find(|message| message["role"] == "user" && message.to_string().contains("看这张图"))
        .expect("有 user")
        .clone()
}

#[tokio::test]
async fn a_picture_whose_blob_is_gone_becomes_a_sentence_and_the_turn_goes_on() {
    let mut home = Home::new();
    // 多给几份回答：一轮说完内核另起标题，也连这台服务器。
    let server = Server::start(hellos(8)).await;
    let (routes, configs) = served(
        &server.base_url,
        serde_json::json!({}),
        "inputs = [\"text\", \"image\"]\n",
    );
    home.configs = configs;
    let handle = home.create(&routes).await;
    let blobs = Blobs::new(home.root.blobs());
    let blob = blobs.put(b"miyu").expect("存得进去");
    let mut pushes = watch(&handle).await;
    let blocks = vec![
        Block::Text(Text::new("看这张图".to_string())),
        Block::Image(Image {
            blob: blob.clone(),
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
    // 存处里那个文件没了：断电后只剩引用、人删了数据根里的文件。
    std::fs::remove_file(blobs.path(&blob)).expect("删得了");
    for (command, words) in [("cmd-2", "再看看"), ("cmd-3", "还在吗")] {
        ask(&handle, command, say(words)).await.expect("会话在跑");
        until_turn_ends(&mut pushes).await;
    }

    let received = server.received();
    let main = |words: &str| {
        received
            .iter()
            .find(|got| String::from_utf8_lossy(&got.body).contains(words))
            .map(|got| got.body.clone())
            .unwrap_or_else(|| panic!("带「{words}」的主请求发出去了"))
    };
    let first = String::from_utf8_lossy(&main("看这张图")).into_owned();
    assert!(
        first.contains("data:image/png;base64,bWl5dQ=="),
        "第一轮照发原图"
    );
    let (second, third) = (main("再看看"), main("还在吗"));
    for body in [&second, &third] {
        let text = String::from_utf8_lossy(body);
        assert!(!text.contains("bWl5dQ=="), "没了的图不发");
        assert_eq!(text.matches(GONE.trim_end()).count(), 1, "图的位置是那一句");
    }
    let said = first_user(&second)["content"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        said.contains(&format!("看这张图\n{GONE}")),
        "照字接在人说的话后面：{said}"
    );
    assert_eq!(first_user(&second), first_user(&third), "两轮那条消息一样");
    let calls = called(&home, &handle);
    assert!(calls.len() >= 3, "三轮都请求了：{}", calls.len());
    assert!(
        calls.iter().all(|call| call.result == CallResult::Ok),
        "每一次都成了：{calls:?}"
    );
}
