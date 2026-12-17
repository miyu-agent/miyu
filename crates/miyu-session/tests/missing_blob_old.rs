//! 以前造的会话也照样换（施工 BL-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款第 3 点）：快照里没有 blob 没了的
//! 两句的老会话，退回现在资源目录里的那两句；快照里有的照快照的，新会话照旧冻住。
//!
//! 资源目录拷一份，造好会话以后把拷的那份 `image-missing.txt` 改成另一句：发出去的是改过的那一句，就是照资源目录读的；还是
//! 原来那一句，就是照快照的。

use std::path::Path;

use crate::support::resources::copy_resources;
use crate::support::routing::{called, hellos, served};
use crate::support::{Home, ask, say, stop, until_turn_ends, watch};
use miyu_http::testkit::Server;
use miyu_kernel::block::{Block, Image, Text};
use miyu_kernel::event::{Body, CallResult};
use miyu_kernel::id::{ContentHash, MediaType, SessionId};
use miyu_kernel::session::Command;
use miyu_policy::Snapshot;
use miyu_session::{Handle, Routes};
use miyu_store::blob::Blobs;

/// 出厂的那一句（新会话的快照里记的）。
const SHIPPED: &str = include_str!("../../../resources/core/drivers/image-missing.txt");

/// 改过以后资源目录里的那一句。
const EDITED: &str = "Edited: the picture here is gone.\n";

/// 一个会话、一台假服务器、拷过的资源目录、图的 blob。
struct World {
    home: Home,
    server: Server,
    routes: Routes,
    resources: std::path::PathBuf,
    session: SessionId,
    blob: ContentHash,
}

/// 造一个会话，人发一张图，说完停下。
async fn world() -> World {
    let mut home = Home::new();
    let resources = copy_resources(&mut home);
    let server = Server::start(hellos(10)).await;
    let (routes, configs) = served(
        &server.base_url,
        serde_json::json!({}),
        "inputs = [\"text\", \"image\"]\n",
    );
    home.configs = configs;
    let handle = home.create(&routes).await;
    let blob = Blobs::new(home.root.blobs())
        .put(b"miyu")
        .expect("存得进去");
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
    drop(pushes);
    stop(&handle).await;
    let session = handle.id().clone();
    World {
        home,
        server,
        routes,
        resources,
        session,
        blob,
    }
}

/// 把会话的快照换成 BL-1 以前造的那份：拿掉 `blob_missing` 那一格，日志里引用快照的地方都指到它。
fn make_old(world: &World) {
    let blobs = Blobs::new(world.home.root.blobs());
    let log = world.home.log(&world.session);
    let Body::SessionCreated(created) = &log[0].body else {
        panic!("第 1 条应该是造会话：{:?}", log[0]);
    };
    let text = String::from_utf8(blobs.get(&created.policy).expect("快照在 blob 里"))
        .expect("快照是 UTF-8");
    let file = include_str!("../../../resources/core/drivers/file-missing.txt");
    let cell = format!(
        ",\"blob_missing\":{{\"image_missing\":{},\"file_missing\":{}}}",
        serde_json::to_string(SHIPPED).expect("写得成"),
        serde_json::to_string(file).expect("写得成")
    );
    assert_eq!(text.matches(&cell).count(), 1, "新快照里有那两句：{text}");
    let old = text.replacen(&cell, "", 1);
    let snapshot = Snapshot::from_bytes(old.as_bytes()).expect("老快照读得懂");
    assert!(
        snapshot.core.drivers.blob_missing.is_none(),
        "老快照里没有那两句"
    );
    let old_hash = blobs.put(old.as_bytes()).expect("存得进");
    let dir = world.home.root.session_dir(&world.session);
    for path in std::fs::read_dir(&dir)
        .expect("读得了")
        .filter_map(Result::ok)
    {
        let path = path.path();
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        if content.contains(&created.policy.to_string()) {
            let content = content.replace(&created.policy.to_string(), &old_hash.to_string());
            std::fs::write(&path, content).expect("写得进");
        }
    }
}

/// 资源目录里那一句改成 [`EDITED`]，删掉图的 blob，载入，再说两轮；交回这两轮的主请求。
async fn after_the_loss(world: &World) -> (Handle, Vec<Vec<u8>>) {
    let file = Path::new(&world.resources).join("core/drivers/image-missing.txt");
    std::fs::write(file, EDITED).expect("改得了");
    let blobs = Blobs::new(world.home.root.blobs());
    std::fs::remove_file(blobs.path(&world.blob)).expect("删得了");
    let handle = world.home.load(&world.session, &world.routes).await;
    let mut pushes = watch(&handle).await;
    for (command, words) in [("cmd-2", "再看看"), ("cmd-3", "还在吗")] {
        ask(&handle, command, say(words)).await.expect("会话在跑");
        until_turn_ends(&mut pushes).await;
    }
    let received = world.server.received();
    let main: Vec<Vec<u8>> = ["再看看", "还在吗"]
        .iter()
        .map(|words| {
            received
                .iter()
                .find(|got| String::from_utf8_lossy(&got.body).contains(words))
                .map(|got| got.body.clone())
                .unwrap_or_else(|| panic!("带「{words}」的主请求发出去了"))
        })
        .collect();
    (handle, main)
}

/// 请求体里人发图的那一条 user 消息。
fn picture_message(body: &[u8]) -> serde_json::Value {
    let json: serde_json::Value = serde_json::from_slice(body).expect("请求是 JSON");
    json["messages"]
        .as_array()
        .expect("有消息")
        .iter()
        .find(|message| message["role"] == "user" && message.to_string().contains("看这张图"))
        .expect("有那一条")
        .clone()
}

#[tokio::test]
async fn an_old_session_falls_back_to_the_sentence_in_the_resources() {
    let world = world().await;
    make_old(&world);
    let (handle, main) = after_the_loss(&world).await;
    for body in &main {
        let text = String::from_utf8_lossy(body);
        assert_eq!(
            text.matches(EDITED.trim_end()).count(),
            1,
            "照资源目录的那一句：{text}"
        );
        assert!(!text.contains(SHIPPED.trim_end()), "老快照里没有出厂那一句");
    }
    assert_eq!(
        picture_message(&main[0]),
        picture_message(&main[1]),
        "两轮那条消息一样"
    );
    let calls = called(&world.home, &handle);
    assert!(
        calls.iter().all(|call| call.result == CallResult::Ok),
        "每一次都成了：{calls:?}"
    );
}

#[tokio::test]
async fn a_session_with_the_sentences_keeps_its_own() {
    let world = world().await;
    let (_, main) = after_the_loss(&world).await;
    for body in &main {
        let text = String::from_utf8_lossy(body);
        assert_eq!(
            text.matches(SHIPPED.trim_end()).count(),
            1,
            "照快照里的那一句：{text}"
        );
        assert!(
            !text.contains(EDITED.trim_end()),
            "资源目录改了不影响新会话"
        );
    }
}
