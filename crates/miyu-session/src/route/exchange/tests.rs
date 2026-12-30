use miyu_drivers::Inputs;
use miyu_http::testkit::Server;
use miyu_kernel::id::ModelName;

use super::super::base::Speaker;
use super::golden::{cases, ready};
use super::samples::media;
use super::*;

fn call(max_output: Option<u32>) -> Call {
    Call {
        model: ModelName::parse("m").expect("合模型名的写法"),
        max_output,
        inputs: Inputs::default(),
        effort: None,
        temperature: None,
        hosted: Vec::new(),
        thinks: false,
        discovery: None,
        prompt_cache_key: None,
    }
}

/// 快满了的主请求（施工 6-11 三补）：输出上限压到请求给的；原来更小的、请求没给的照原样；原来没写的照它写。
#[test]
fn the_output_is_capped_only_when_the_request_says_so() {
    assert_eq!(capped(&call(Some(8192)), None), None, "平常的照原样");
    assert_eq!(
        capped(&call(Some(8192)), Some(9000)),
        None,
        "原来更小的照原样"
    );
    assert_eq!(capped(&call(Some(8192)), Some(8192)), None);
    assert_eq!(
        capped(&call(Some(8192)), Some(5000)).and_then(|call| call.max_output),
        Some(5000)
    );
    assert_eq!(
        capped(&call(None), Some(5000)).and_then(|call| call.max_output),
        Some(5000),
        "原来没写的照它写：供应商默认的输出可能超窗口"
    );
}

/// 临时的数据根：写上标记（blob 只在数据根里建目录，施工 TMP-1）。
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("miyu-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("建得了临时目录");
    std::fs::write(
        dir.join(miyu_store::root::MARKER),
        miyu_store::root::MARKER_TEXT,
    )
    .expect("写得进标记");
    dir
}

/// 一个存处：几样附件里除了 `gone` 都存上。
fn store(at: std::path::PathBuf, media: &super::samples::Media, gone: &[&ContentHash]) -> Blobs {
    let blobs = Blobs::new(at);
    for bytes in [&media.png, &media.jpeg, &media.pdf, &media.notes] {
        if !gone.contains(&&ContentHash::of(bytes)) {
            blobs.put(bytes).expect("存得进 blob");
        }
    }
    blobs
}

/// 编码要的 blob 有、却取不出来（施工 V-38 以后照旧，施工 BL-1 起只剩这一种）：坏了的、（Unix 上）没有读权限的，照原样发的
/// 图和照字放进消息的文件都报「其他」，说是哪一个，一个字节都不发，也不报「发出去了」。可能只是一时的，不换成字。
#[tokio::test]
async fn a_blob_that_cannot_be_read_is_reported_and_nothing_is_sent() {
    let dir = scratch("v38-unreadable");
    let media = media();
    let png = ContentHash::of(&media.png);
    let notes = ContentHash::of(&media.notes);
    let mut broken = vec![(&png, "corrupt")];
    if cfg!(unix) {
        broken.push((&png, "unreadable"));
        broken.push((&notes, "unreadable"));
    }
    for (bad, how) in broken {
        let at = dir.join(format!("blobs-{}-{how}", bad.hex()));
        store(at.clone(), &media, &[]);
        match how {
            "corrupt" => {
                let mut tampered = media.png.clone();
                tampered[100] ^= 1;
                std::fs::write(Blobs::new(at.clone()).path(bad), tampered).expect("改得了");
            }
            _ => forbid(&Blobs::new(at.clone()).path(bad)),
        }
        // 另造的 `Blobs` 没核对过：坏了的照算出来。
        let blobs = Blobs::new(at);
        // openai-chat 默认那一套看不了图：图那一回不用 blob。
        for (driver, call, request, placeholders) in cases(&media) {
            let sees = call.inputs.images;
            let server = Server::start(Vec::new()).await;
            let ready = ready(&server, driver, call, placeholders);
            let mut sent = false;
            let exchanged = exchange(
                &ready,
                Cow::Borrowed(&request),
                None,
                &blobs,
                crate::timing::Lead::default(),
                std::future::pending(),
                |_| sent = true,
            )
            .await;
            if *bad == png && !sees {
                continue;
            }
            let Exchanged::Missing(error) = exchanged else {
                panic!("{bad} {how} 取不出来却发了");
            };
            assert_eq!(error.class, ErrorClass::Unclassified);
            assert!(error.message.contains(bad.as_str()), "{}", error.message);
            assert!(!sent, "没报发出去了");
            assert!(server.received().is_empty(), "一个字节都没发");
        }
    }
    miyu_store::testkit::remove_tree(&dir);
}

/// 拿掉读权限（Unix）：文件还在，读不了。
#[cfg(unix)]
fn forbid(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).expect("改得了权限");
}

#[cfg(not(unix))]
fn forbid(_: &std::path::Path) {
    unreachable!("只在 Unix 上拿掉读权限")
}

/// blob 存处里没有了（施工 BL-1）：那一块换成一句话照常发出去，看不了图的那一套也写这一句；发出去的就是把那一块亲手写成
/// 同一句字、照驱动编出来的字节。
#[tokio::test]
async fn a_missing_blob_is_replaced_and_the_request_goes_out() {
    let dir = scratch("bl1-missing");
    let media = media();
    let png = ContentHash::of(&media.png);
    let notes = ContentHash::of(&media.notes);
    let image = "An image was attached here, but its data is no longer available.";
    let file = "A file was attached here (笔记.txt), but its data is no longer available.";
    let done = miyu_http::testkit::Reply::stream(vec![miyu_http::testkit::Piece::Bytes(
        b"data: [DONE]\n\n".to_vec(),
    )]);
    for (gone, said) in [(&png, image), (&notes, file)] {
        let blobs = store(dir.join(format!("blobs-{}", gone.hex())), &media, &[gone]);
        for (driver, call, request, placeholders) in cases(&media) {
            let server = Server::start(vec![done.clone()]).await;
            let ready = ready(&server, driver, call, placeholders);
            let exchanged = exchange(
                &ready,
                Cow::Borrowed(&request),
                None,
                &blobs,
                crate::timing::Lead::default(),
                std::future::pending(),
                |_| {},
            )
            .await;
            assert!(
                matches!(exchanged, Exchanged::Ended { .. }),
                "{gone} 没了照常发"
            );
            let received = server.received();
            let body = &received[0].body;
            let mut expected = request.clone();
            miyu_drivers::replace_missing(
                &mut expected,
                &std::collections::BTreeSet::from([gone.clone()]),
                &ready.texts,
            );
            assert!(
                String::from_utf8_lossy(body).contains(said),
                "那一块的位置是这一句"
            );
            super::super::placeholder::fill(&mut expected, &ready.placeholders);
            let Speaker::Builtin(driver) = &ready.speaker else {
                unreachable!("样本都是内置驱动")
            };
            let present: BTreeMap<ContentHash, Vec<u8>> = driver
                .blobs_needed(&expected, &ready.call)
                .into_iter()
                .map(|hash| {
                    let bytes = blobs.get(&hash).expect("还在的取得出");
                    (hash, bytes)
                })
                .collect();
            let encoded = driver
                .encode(&expected, &ready.call, &present)
                .expect("编得了");
            assert!(encoded.body == *body, "发出去的就是换过的请求编出来的");
        }
    }
    miyu_store::testkit::remove_tree(&dir);
}
