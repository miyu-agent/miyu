use serde_json::json;

use miyu_kernel::block::{Block, Text};
use miyu_mcp::{Called, Content};

use super::*;

/// 1×1 的 PNG。
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn texts() -> Texts {
    Texts {
        unavailable: "U {name}\n".to_string(),
        timed_out: "T {name} {seconds}\n".to_string(),
        crashed: "C {name}\n".to_string(),
        not_shown: "[{mime}, {bytes} bytes, not shown]\n".to_string(),
        cut: "[{cut} more characters were cut]\n".to_string(),
        cut_saved: "[{cut} more characters were cut, all in {path}]\n".to_string(),
    }
}

fn called(content: Vec<Content>) -> Called {
    Called {
        content,
        structured: None,
        is_error: false,
    }
}

fn words(done: &Done) -> Vec<&str> {
    done.blocks
        .iter()
        .map(|block| match block {
            Block::Text(Text { text, .. }) => text.as_str(),
            other => panic!("不是字：{other:?}"),
        })
        .collect()
}

/// 文字照原文、照先后；`isError` 的算出错。
#[test]
fn text_is_kept_and_an_error_stays_an_error() {
    let done = done(
        Called {
            is_error: true,
            ..called(vec![
                Content::Text("one".to_string()),
                Content::Text("two".to_string()),
            ])
        },
        &texts(),
        None,
    );
    assert!(done.error);
    assert_eq!(words(&done), ["one", "two"]);
}

/// 收得了的图交回成图（执行器存）；解不开、不是那四种的写一行说没给她，照 base64 的长度算字节。
#[test]
fn a_picture_is_handed_over_and_anything_else_is_named() {
    let done = done(
        called(vec![
            Content::Image {
                data: PNG.to_string(),
                mime: "image/png".to_string(),
            },
            Content::Text("a picture".to_string()),
            Content::Image {
                data: "aGk=".to_string(),
                mime: "image/png".to_string(),
            },
            Content::Audio {
                data: "aGVsbG8=".to_string(),
                mime: "audio/wav".to_string(),
            },
        ]),
        &texts(),
        None,
    );
    assert_eq!(done.images.len(), 1);
    assert_eq!((done.images[0].width, done.images[0].height), (1, 1));
    assert_eq!(
        words(&done),
        [
            "a picture",
            "[image/png, 2 bytes, not shown]",
            "[audio/wav, 5 bytes, not shown]"
        ]
    );
}

/// 一张真的 `side` × `side` 的 PNG，写成 base64。
fn square(side: u32) -> String {
    let image = image::RgbImage::from_pixel(side, side, image::Rgb([200, 40, 40]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    base64::engine::general_purpose::STANDARD.encode(out.into_inner())
}

/// 超了上限的图先缩（施工 IMG-1，原来整张丢）：3000×3000 的交回 2000×2000 的 JPEG；1500 的一个字节不动；只有文件头、缩不了的
/// 照旧写一行说没给她。带图的在阻塞线程里换，结果一样。
#[tokio::test]
async fn a_picture_over_the_limit_is_shrunk_before_it_is_dropped() {
    let small = square(1500);
    let big = called(vec![
        Content::Image {
            data: square(3000),
            mime: "image/png".to_string(),
        },
        Content::Image {
            data: small.clone(),
            mime: "image/png".to_string(),
        },
    ]);
    let got = settled(big, &texts(), None).await.expect("换得了");
    assert_eq!(got.images.len(), 2);
    let shrunk = &got.images[0];
    assert_eq!((shrunk.width, shrunk.height), (2000, 2000));
    assert_eq!(shrunk.media_type.as_str(), "image/jpeg");
    assert_eq!(picture::measure(&shrunk.bytes), Some((2000, 2000)));
    let kept = &got.images[1];
    let original = base64::engine::general_purpose::STANDARD
        .decode(small)
        .unwrap();
    assert_eq!(kept.bytes, original, "不超的一个字节不动");
    assert_eq!(kept.media_type.as_str(), "image/png");
    // 只有文件头的 3000×10：量得出、解不开。
    let mut header = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    header.extend_from_slice(&3000u32.to_be_bytes());
    header.extend_from_slice(&10u32.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let data = base64::engine::general_purpose::STANDARD.encode(header);
    let done = done(
        called(vec![Content::Image {
            data,
            mime: "image/png".to_string(),
        }]),
        &texts(),
        None,
    );
    assert!(done.images.is_empty());
    assert_eq!(words(&done), ["[image/png, 33 bytes, not shown]"]);
}

/// 链接写成 `[名字](地址)`，没名字的写地址；带文字的资源照文字，二进制的写一行，都没有的写地址；认不出的照紧凑的 JSON。
#[test]
fn links_resources_and_unknown_content_become_lines() {
    let done = done(
        called(vec![
            Content::Link {
                uri: "file:///notes.txt".to_string(),
                name: Some("notes".to_string()),
            },
            Content::Link {
                uri: "https://example.invalid/".to_string(),
                name: None,
            },
            Content::Resource {
                uri: "file:///a.txt".to_string(),
                mime: Some("text/plain".to_string()),
                text: Some("inside".to_string()),
                blob: None,
            },
            Content::Resource {
                uri: "file:///a.bin".to_string(),
                mime: None,
                text: None,
                blob: Some("AAAA".to_string()),
            },
            Content::Resource {
                uri: "file:///empty".to_string(),
                mime: None,
                text: None,
                blob: None,
            },
            Content::Other(json!({"type": "hologram", "depth": 3})),
        ]),
        &texts(),
        None,
    );
    assert_eq!(
        words(&done),
        [
            "[notes](file:///notes.txt)",
            "https://example.invalid/",
            "inside",
            "[application/octet-stream, 3 bytes, not shown]",
            "file:///empty",
            r#"{"depth":3,"type":"hologram"}"#,
        ]
    );
}

/// 一段文字都没有的照结构化结果写紧凑的 JSON；有文字的不另写；什么都没有的交一段空的。结构化结果另外原样交给脚本。
#[test]
fn structured_content_stands_in_only_when_there_is_no_text() {
    let structured = done(
        Called {
            structured: Some(json!({"answer": 42})),
            ..called(Vec::new())
        },
        &texts(),
        None,
    );
    assert_eq!(words(&structured), [r#"{"answer":42}"#]);
    let both = done(
        Called {
            structured: Some(json!({"answer": 42})),
            ..called(vec![Content::Text("42".to_string())])
        },
        &texts(),
        None,
    );
    assert_eq!(words(&both), ["42"]);
    assert_eq!(words(&done(called(Vec::new()), &texts(), None)), [""]);
    // 给脚本的（施工 M-2）：有没有文字都原样交；没有的不交，出错的不交。
    assert_eq!(structured.data, Some(json!({"answer": 42})));
    assert_eq!(both.data, Some(json!({"answer": 42})));
    assert_eq!(done(called(Vec::new()), &texts(), None).data, None);
    let failed = done(
        Called {
            structured: Some(json!({"answer": 42})),
            is_error: true,
            ..called(vec![Content::Text("boom".to_string())])
        },
        &texts(),
        None,
    );
    assert_eq!(failed.data, None);
}

/// 文字加起来超过 10 万个字符的，留前 10 万个（截在中间的那一段截短，后面的不要），末尾写一行截掉了多少。
#[test]
fn long_text_is_cut_at_the_limit() {
    let one = done(
        called(vec![Content::Text("x".repeat(LIMIT + 5))]),
        &texts(),
        None,
    );
    let words_of_one = words(&one);
    assert_eq!(words_of_one.len(), 2);
    assert_eq!(words_of_one[0].chars().count(), LIMIT);
    assert_eq!(words_of_one[1], "[5 more characters were cut]");
    let many = done(
        called(vec![
            Content::Text("a".repeat(60_000)),
            Content::Text("字".repeat(60_000)),
            Content::Text("c".repeat(10)),
        ]),
        &texts(),
        None,
    );
    let words_of_many = words(&many);
    assert_eq!(words_of_many.len(), 3);
    assert_eq!(words_of_many[1], "字".repeat(40_000));
    assert_eq!(words_of_many[2], "[20010 more characters were cut]");
    let exact = done(
        called(vec![Content::Text("y".repeat(LIMIT))]),
        &texts(),
        None,
    );
    assert_eq!(words(&exact).len(), 1, "正好在线上的不截");
}

/// 截了的整份另存盘、写明在哪（施工 SO-1）：几段之间换行；存不成的（数据根不在）照旧只说截掉了多少；没截的不存。
#[tokio::test]
async fn a_cut_text_is_saved_whole_and_says_where() {
    let (data, dir) = crate::test_support::temp_root("mcp-cut");
    let session =
        miyu_kernel::id::SessionId::parse("01a12f08-e382-70dc-942b-5deddc48d4da").unwrap();
    let keep = miyu_store::outputs::place(&data, &session, "call_4_1");
    let long = || {
        called(vec![
            Content::Text("a".repeat(LIMIT)),
            Content::Text("the end".to_string()),
        ])
    };
    let saved = settled(long(), &texts(), Some(keep.clone())).await.unwrap();
    let note = words(&saved)[1].to_string();
    let path = note
        .strip_prefix("[7 more characters were cut, all in ")
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_else(|| panic!("{note}"));
    let whole = std::fs::read_to_string(path).unwrap();
    assert_eq!(whole, format!("{}\nthe end", "a".repeat(LIMIT)));
    std::fs::remove_file(path).unwrap();
    let short = called(vec![Content::Text("short".to_string())]);
    assert_eq!(words(&done(short, &texts(), Some(&keep))), ["short"]);
    assert_eq!(std::fs::read_dir(data.var_tmp()).unwrap().count(), 0);
    drop(dir);
    let lost = settled(long(), &texts(), Some(keep)).await.unwrap();
    assert_eq!(words(&lost)[1], "[7 more characters were cut]");
}
