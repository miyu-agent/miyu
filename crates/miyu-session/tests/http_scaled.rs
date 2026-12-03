//! 日志里的大图发请求时换成缩好的那一份（施工 IMG-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 7 款）：会话里人
//! 发过一张 4000×3000 的图（IMG-1 以前收得进的），接着说两轮，两次主请求里的图字节一样，是 2000×1500 的那一份；原图不动；第二轮
//! 照记下的发，原图没了也一样（没再解码）。

use std::io::Cursor;

use base64::Engine as _;

use crate::support::routing::{hellos, served};
use crate::support::{Home, ask, say, until_turn_ends, watch};
use miyu_http::testkit::Server;
use miyu_kernel::block::{Block, Image, Text};
use miyu_kernel::id::MediaType;
use miyu_kernel::session::Command;
use miyu_store::blob::Blobs;

/// 一张真的 4000×3000 的 PNG。
fn big_png() -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(4000, 3000, |x, y| {
        image::Rgb([(x % 251) as u8, (y % 241) as u8, 90])
    }))
    .write_to(&mut out, image::ImageFormat::Png)
    .expect("编得了");
    out.into_inner()
}

/// 请求体里的图：`data:` 开头的那一段，到引号为止。没有图的（起标题这类）是空的。
fn data_url(body: &[u8]) -> Option<String> {
    let body = String::from_utf8_lossy(body);
    let start = body.find("data:image/")?;
    let end = start + body[start..].find('"')?;
    Some(body[start..end].to_string())
}

#[tokio::test]
async fn an_old_big_image_goes_out_scaled_and_the_same_every_time() {
    let mut home = Home::new();
    // 多给几份回答：一轮说完内核另起标题，也连这台服务器。
    let server = Server::start(hellos(6)).await;
    let (routes, configs) = served(
        &server.base_url,
        serde_json::json!({}),
        "inputs = [\"text\", \"image\"]\n",
    );
    home.configs = configs;
    let handle = home.create(&routes).await;
    let blobs = Blobs::new(home.root.blobs());
    let original = big_png();
    let blob = blobs.put(&original).expect("存得进去");
    let mut pushes = watch(&handle).await;
    // 不经 `blob.put`：照 IMG-1 以前收下、记进日志的样子，宽高照原图。
    let blocks = vec![
        Block::Text(Text {
            text: "看这张图".to_string(),
        }),
        Block::Image(Image {
            blob: blob.clone(),
            name: None,
            media_type: MediaType::parse("image/png").expect("合写法"),
            width: 4000,
            height: 3000,
            path: None,
        }),
    ];
    ask(
        &handle,
        "cmd-1",
        Command::Send {
            blocks,
            urgent: false,
            venue: None,
        },
    )
    .await
    .expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    assert_eq!(blobs.get(&blob).expect("原图还在"), original, "原图不改");
    // 原图没了，第二轮照记下的发：没再取原图、没再解码。
    std::fs::remove_file(blobs.path(&blob)).expect("删得了");
    ask(&handle, "cmd-2", say("再看看"))
        .await
        .expect("会话在跑");
    until_turn_ends(&mut pushes).await;

    let sent: Vec<String> = server
        .received()
        .iter()
        .filter_map(|received| data_url(&received.body))
        .collect();
    assert_eq!(sent.len(), 2, "两轮的主请求都带着图");
    assert_eq!(sent[0], sent[1], "两次发出去的字节一样");
    let encoded = sent[0]
        .strip_prefix("data:image/jpeg;base64,")
        .expect("缩好的是 JPEG");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .expect("是 base64");
    assert_eq!(miyu_tool::picture::measure(&bytes), Some((2000, 1500)));
    // 日志里记的还是原图。
    let logged = home.log(handle.id());
    assert!(
        logged.iter().any(|event| serde_json::to_string(&event.body)
            .is_ok_and(|body| body.contains(blob.as_str()))),
        "日志不改"
    );
}
