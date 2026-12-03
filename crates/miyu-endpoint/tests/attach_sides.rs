//! 图每边 2000（施工 IMG-1，`internal/blueprint/protocol.md` 的 `session.send` 第 4 条）：`blob.put` 照存着的上限原样存 3000×3000
//! 的；进会话时缩成 2000×2000 的那一份另存，块照它写，原图照样在；1500×1500 的一个字节不动；以前收下的 3000 的 blob 照收、照缩，
//! 不拒。

use std::io::Cursor;

use serde_json::{Value, json};

use miyu_kernel::block::{Block, Image};
use miyu_kernel::event::Body;
use miyu_kernel::id::ContentHash;
use miyu_session::testkit::{Play, Script};
use miyu_store::blob::Blobs;

use crate::support::*;

/// 一张真的 `side` × `side` 的 PNG。
fn square(side: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        side,
        side,
        image::Rgb([40, 80, 120]),
    ))
    .write_to(&mut out, image::ImageFormat::Png)
    .expect("编得了");
    out.into_inner()
}

/// 在工作目录里写一个文件、传上去，交回回应的 `result`。
async fn put(client: &mut Client, home: &Home, name: &str, bytes: &[u8]) -> Value {
    let path = home.work.join(name);
    std::fs::write(&path, bytes).expect("写得了");
    let reply = client.call("p", "blob.put", json!({"path": path})).await;
    reply["result"].clone()
}

/// 会话 `session` 日志里人说的第一张图。
fn first_image(home: &Home, session: &str) -> Image {
    home.log(session)
        .into_iter()
        .find_map(|event| match event.body {
            Body::MessageUser(message) => {
                message.blocks.into_iter().find_map(|block| match block {
                    Block::Image(image) => Some(image),
                    _ => None,
                })
            }
            _ => None,
        })
        .expect("记了图")
}

/// 说一句带这个附件的话。
async fn send(client: &mut Client, id: &str, session: &str, attachment: Value) -> Value {
    client
        .call(
            id,
            "session.send",
            json!({"session": session, "text": "看看", "attachments": [attachment]}),
        )
        .await
}

#[tokio::test]
async fn a_picture_goes_into_the_session_at_two_thousand_and_a_smaller_one_untouched() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。"), Play::Says("好。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    // `blob.put` 是通用的存处（人格的背景图也经它）：3000 的原样存。
    let big = square(3000);
    let stored = put(&mut client, &home, "big.png", &big).await;
    assert_eq!(stored["blob"], ContentHash::of(&big).as_str(), "{stored}");
    assert_eq!(stored["width"], 3000);
    // 进会话时缩到 2000，块照缩好的写；原图照样在。
    let session = client.create("c1", "~").await;
    let reply = send(&mut client, "c2", &session, stored).await;
    assert!(reply["result"]["events"].is_array(), "{reply}");
    home.until_turns(&session, 1).await;
    let image = first_image(&home, &session);
    assert_eq!((image.width, image.height), (2000, 2000));
    assert_eq!(image.media_type.as_str(), "image/jpeg");
    let blobs = Blobs::new(home.root.blobs());
    let shrunk = blobs.get(&image.blob).expect("缩好的存了");
    assert_eq!(miyu_tool::picture::measure(&shrunk), Some((2000, 2000)));
    assert_eq!(blobs.get(&ContentHash::of(&big)).expect("原图在"), big);
    // 1500 的一个字节不动。
    let small = square(1500);
    let stored = put(&mut client, &home, "small.png", &small).await;
    assert_eq!(stored["blob"], ContentHash::of(&small).as_str(), "{stored}");
    let other = client.create("c3", "~").await;
    let reply = send(&mut client, "c4", &other, stored).await;
    assert!(reply["result"]["events"].is_array(), "{reply}");
    let image = first_image(&home, &other);
    assert_eq!(image.blob, ContentHash::of(&small));
    assert_eq!((image.width, image.height), (1500, 1500));
}

/// IMG-1 以前收下的大图（不经 `blob.put`，直接在 blob 库里）：`session.send` 照收，缩到 2000，不拒。
#[tokio::test]
async fn a_stored_picture_from_before_is_taken_and_shrunk() {
    let home = Home::new();
    let mut client = Client::connect(home.core(&Script::new([Play::Says("好。")])));
    client.hello().await;
    let old = square(3000);
    let blob = Blobs::new(home.root.blobs()).put(&old).expect("存得进");
    let session = client.create("c1", "~").await;
    let attachment = json!({"blob": blob.as_str(), "name": "old.png", "media_type": "image/png"});
    let reply = send(&mut client, "c2", &session, attachment).await;
    assert!(reply["result"]["events"].is_array(), "{reply}");
    let image = first_image(&home, &session);
    assert_eq!((image.width, image.height), (2000, 2000));
    assert_ne!(image.blob, blob);
}
