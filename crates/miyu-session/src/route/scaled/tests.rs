//! 换大图（施工 IMG-1）：没有大图的原样借着、不碰磁盘；4000 像素的换成 2000 的那一份，原图不动；第二次照记下的发同一份，原图
//! 没了也一样（没再解码）；解不开的照原图。

use std::borrow::Cow;
use std::io::Cursor;

use miyu_kernel::block::{Image, Text};
use miyu_kernel::id::MediaType;

use super::*;

/// 一个带数据根标记的临时目录里的 blob 库（blob 只在数据根里建目录，施工 TMP-1）。
struct Store {
    dir: std::path::PathBuf,
    blobs: Blobs,
}

impl Store {
    fn new(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("miyu-img1-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建得了临时目录");
        std::fs::write(
            dir.join(miyu_store::root::MARKER),
            miyu_store::root::MARKER_TEXT,
        )
        .expect("写得进标记");
        let blobs = Blobs::new(dir.join("blobs"));
        Store { dir, blobs }
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        miyu_store::testkit::remove_tree(&self.dir);
    }
}

/// 一张真的 `width` × `height` 的 PNG。
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        width,
        height,
        image::Rgb([90, 30, 160]),
    ))
    .write_to(&mut out, image::ImageFormat::Png)
    .expect("编得了");
    out.into_inner()
}

fn image(blob: &ContentHash, (width, height): (u32, u32)) -> Block {
    Block::Image(Image {
        blob: blob.clone(),
        name: None,
        media_type: MediaType::parse("image/png").expect("合写法"),
        width,
        height,
        path: None,
    })
}

fn request(blocks: Vec<Block>) -> Request {
    Request {
        tools: Vec::new(),
        system: String::new(),
        messages: vec![Message::User { blocks }],
        stable: 0,
        continuation: false,
        described: BTreeMap::new(),
        output_cap: None,
        used: None,
        tail: None,
    }
}

fn images(request: &Request) -> Vec<Image> {
    blocks(&request.messages[0])
        .iter()
        .filter_map(|block| match block {
            Block::Image(image) => Some(image.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_request_without_big_images_is_passed_through_untouched() {
    let store = Store::new("small");
    let small = ContentHash::of(b"never stored");
    let asked = request(vec![
        Block::Text(Text {
            text: "看".to_string(),
        }),
        image(&small, (2000, 1500)),
    ]);
    let sent = scaled(Cow::Borrowed(&asked), &store.blobs).await;
    assert!(matches!(sent, Cow::Borrowed(_)), "没拷");
    assert!(!store.dir.join("blobs").exists(), "没碰磁盘");
}

#[tokio::test]
async fn a_big_image_is_scaled_once_and_sent_the_same_way_after() {
    let store = Store::new("big");
    let original = png(4000, 3000);
    let big = store.blobs.put(&original).expect("存得进");
    let small_bytes = png(10, 10);
    let small = store.blobs.put(&small_bytes).expect("存得进");
    let asked = request(vec![image(&big, (4000, 3000)), image(&small, (10, 10))]);

    let first = scaled(Cow::Borrowed(&asked), &store.blobs).await;
    let sent = images(&first);
    assert_eq!((sent[0].width, sent[0].height), (2000, 1500));
    assert_eq!(sent[0].media_type.as_str(), "image/jpeg");
    assert_ne!(sent[0].blob, big);
    let bytes = store.blobs.get(&sent[0].blob).expect("缩好的存了");
    assert_eq!(picture::measure(&bytes), Some((2000, 1500)));
    assert_eq!(sent[1], images(&asked)[1], "小图不动");
    assert_eq!(
        store.blobs.get(&big).expect("原图还在"),
        original,
        "原图不改"
    );
    assert_eq!(images(&asked)[0].blob, big, "交进来的请求不改");

    // 原图没了，第二次照记下的发同一份：没再取原图、没再解码。
    std::fs::remove_file(store.blobs.path(&big)).expect("删得了");
    let second = scaled(Cow::Borrowed(&asked), &store.blobs).await;
    assert_eq!(images(&second), sent, "两次换上的一样");
    assert_eq!(*second, *first);
}

#[tokio::test]
async fn a_big_image_that_does_not_decode_is_sent_as_it_was() {
    let store = Store::new("broken");
    let broken = store
        .blobs
        .put(b"\x89PNG\r\n\x1a\nnot really")
        .expect("存得进");
    let missing = ContentHash::of(b"never stored");
    let asked = request(vec![
        image(&broken, (4000, 3000)),
        image(&missing, (3000, 10)),
    ]);
    let sent = scaled(Cow::Borrowed(&asked), &store.blobs).await;
    assert_eq!(*sent, asked, "缩不了的照原图");
    assert!(matches!(sent, Cow::Borrowed(_)));
}
