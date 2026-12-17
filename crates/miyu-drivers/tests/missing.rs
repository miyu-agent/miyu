//! blob 没了的图片、文件换成一句话（施工 BL-1，`internal/blueprint/drivers/openai-chat.md` 第 9 条，`session/actor.md`「8. 经
//! 路由请求」第 8 款）：执行器照 [`referenced`] 问存处，没了的交给 [`replace_missing`] 换成字，驱动照字编。三个驱动（openai-chat
//! 看得了图、看不了图两套，anthropic，openai-responses）里：那一句在原来那一块的位置，换出来的请求和亲手把那一块写成同一句
//! 字的一样，编出来的字节也一样；人附的图、文件，工具结果里的图；以前造的快照里没有这两句的一块都不换；只列 user、tool 里的。

use std::collections::{BTreeMap, BTreeSet};

use crate::support::{
    call, claude, file, gpt, id, image, named_image, read_tool, sees_all, sources, text, texts,
    tool_call,
};
use miyu_drivers::openai_chat::Compat;
use miyu_drivers::{
    Anthropic, Call, Driver, DriverTextSources, DriverTexts, EncodeError, Inputs, OpenAiChat,
    OpenAiResponses, referenced, replace_missing,
};
use miyu_kernel::block::{Block, Text};
use miyu_kernel::id::ContentHash;
use miyu_kernel::request::{Message, Request};

/// 图片的那一句，照出厂的原文。
const IMAGE_GONE: &str = "An image was attached here, but its data is no longer available.\n";

/// 文件的那一句，文件名照 `name` 换进去。
fn file_gone(name: &str) -> String {
    format!("A file was attached here ({name}), but its data is no longer available.\n")
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really a picture";
const JPEG: &[u8] = b"\xff\xd8\xff\xe0screenshot";
const PDF: &[u8] = b"%PDF-1.4\nreport";
const NOTES: &[u8] = b"line one\nline two\n";

/// 人附了一张带名字的图、一个 PDF、一个文本文件；她读了一下，工具结果里文字夹着一张图；人又说了一句。
fn request() -> Request {
    Request {
        tools: vec![read_tool()],
        system: "You are a helpful assistant.".to_string(),
        messages: vec![
            Message::User {
                blocks: vec![
                    text("看这些"),
                    named_image(PNG, "晚霞.png", "image/png"),
                    file(PDF, "报告.pdf", "application/pdf"),
                    file(NOTES, "笔记.txt", "text/plain"),
                ],
            },
            Message::Assistant {
                blocks: vec![
                    text("我看一下。"),
                    tool_call("call_1_1", "read", r#"{"path":"/a.png"}"#, None),
                ],
            },
            Message::Tool {
                call_id: id("call_1_1"),
                error: false,
                blocks: vec![text("结果"), image(JPEG, "image/jpeg"), text("完")],
            },
            Message::User {
                blocks: vec![text("怎么样")],
            },
        ],
        stable: 0,
        continuation: false,
        described: Default::default(),
        output_cap: None,
        used: None,
        tail: None,
    }
}

/// 亲手换：请求里 blob 是 `blob` 的那一块写成 `said`。
fn by_hand(mut request: Request, blob: &ContentHash, said: &str) -> Request {
    for message in &mut request.messages {
        let (Message::User { blocks }
        | Message::Assistant { blocks }
        | Message::Tool { blocks, .. }) = message;
        for block in blocks {
            let hit = match block {
                Block::Image(image) => image.blob == *blob,
                Block::File(file) => file.blob == *blob,
                _ => false,
            };
            if hit {
                *block = Block::Text(Text::new(said.to_string()));
            }
        }
    }
    request
}

/// 四套：名字、驱动、调用。
fn drivers() -> Vec<(&'static str, Box<dyn Driver>, Call)> {
    vec![
        (
            "chat-sees",
            Box::new(OpenAiChat::new(Compat::default(), texts())),
            call(sees_all(), None),
        ),
        (
            "chat-blind",
            Box::new(OpenAiChat::new(Compat::default(), texts())),
            call(Inputs::default(), None),
        ),
        (
            "anthropic",
            Box::new(Anthropic::new(texts())),
            claude(sees_all(), None),
        ),
        (
            "responses",
            Box::new(OpenAiResponses::new(texts())),
            gpt(sees_all(), None),
        ),
    ]
}

/// 存处里还在的：四样里去掉 `gone`。
fn present(gone: &BTreeSet<ContentHash>) -> BTreeMap<ContentHash, Vec<u8>> {
    [PNG, JPEG, PDF, NOTES]
        .into_iter()
        .map(|bytes| (ContentHash::of(bytes), bytes.to_vec()))
        .filter(|(hash, _)| !gone.contains(hash))
        .collect()
}

#[test]
fn each_driver_writes_the_sentence_where_the_attachment_was() {
    let cases: Vec<(Vec<&[u8]>, Vec<String>)> = vec![
        (vec![PNG], vec![IMAGE_GONE.to_string()]),
        (vec![JPEG], vec![IMAGE_GONE.to_string()]),
        (vec![PDF], vec![file_gone("报告.pdf")]),
        (vec![NOTES], vec![file_gone("笔记.txt")]),
        (
            vec![PNG, JPEG, PDF, NOTES],
            vec![
                IMAGE_GONE.to_string(),
                IMAGE_GONE.to_string(),
                file_gone("报告.pdf"),
                file_gone("笔记.txt"),
            ],
        ),
    ];
    for (lost, said) in cases {
        let gone: BTreeSet<ContentHash> = lost.iter().map(|bytes| ContentHash::of(bytes)).collect();
        let mut replaced = request();
        assert_eq!(replace_missing(&mut replaced, &gone, &texts()), lost.len());
        let mut expected = request();
        for (bytes, said) in lost.iter().zip(&said) {
            expected = by_hand(expected, &ContentHash::of(bytes), said);
        }
        assert_eq!(replaced, expected, "只换了没了的那几块，别的一个不动");
        for (name, driver, call) in drivers() {
            let blobs = present(&gone);
            // 改以前：要用的 blob 没交进来，编码报缺了哪一个，什么都不发。
            let needed = driver.blobs_needed(&request(), &call);
            if needed.iter().any(|hash| gone.contains(hash)) {
                assert!(
                    matches!(
                        driver.encode(&request(), &call, &blobs),
                        Err(EncodeError::MissingBlob(_))
                    ),
                    "{name}：没换的照旧报缺"
                );
            }
            let encoded = driver
                .encode(&replaced, &call, &blobs)
                .expect("换过的编得了");
            let by_hand = driver
                .encode(&expected, &call, &blobs)
                .expect("亲手换的编得了");
            assert!(encoded.body == by_hand.body, "{name}：字节和亲手换的一样");
            assert_eq!(encoded.messages, by_hand.messages, "{name}");
            let body = String::from_utf8(encoded.body).expect("UTF-8");
            let count = body.matches("but its data is no longer available.").count();
            assert_eq!(count, lost.len(), "{name}：一块一句：{body}");
        }
    }
}

/// 位置：user 里照字接在前面的字后面；工具结果里就地留在结果里，不挪到后面那条 user（同看不了图的占位）。
#[test]
fn the_sentence_stays_where_the_block_was() {
    let gone = BTreeSet::from([ContentHash::of(PNG), ContentHash::of(JPEG)]);
    let mut replaced = request();
    replace_missing(&mut replaced, &gone, &texts());
    let body = OpenAiChat::new(Compat::default(), texts())
        .encode(&replaced, &call(sees_all(), None), &present(&gone))
        .expect("编得了")
        .body;
    let json: serde_json::Value = serde_json::from_slice(&body).expect("是 JSON");
    let messages = json["messages"].as_array().expect("几条");
    let user = messages[1]["content"][0]["text"]
        .as_str()
        .expect("头一段是字");
    assert!(user.starts_with(&format!("看这些\n{IMAGE_GONE}")), "{user}");
    let tool = messages
        .iter()
        .find(|message| message["role"] == "tool")
        .expect("有工具结果");
    assert_eq!(tool["content"], format!("结果\n{IMAGE_GONE}完").as_str());
    let text = String::from_utf8(body).expect("UTF-8");
    assert!(
        !text.contains("Images and files returned by the tool calls above."),
        "没有挪到后面的图了：{text}"
    );
}

/// 以前造的快照里没有这两句：一块都不换，照旧由编码报缺了哪一个。什么都没了的请求原样不动。
#[test]
fn without_the_sentences_or_without_anything_gone_nothing_changes() {
    let old = DriverTexts::new(DriverTextSources {
        blob_missing: None,
        ..sources()
    })
    .expect("用得了");
    let gone = BTreeSet::from([ContentHash::of(PNG), ContentHash::of(NOTES)]);
    let mut kept = request();
    assert_eq!(replace_missing(&mut kept, &gone, &old), 0);
    assert_eq!(kept, request());
    assert_eq!(old.image_missing(), None);
    assert_eq!(old.file_missing("a.txt"), None);
    let mut kept = request();
    assert_eq!(replace_missing(&mut kept, &BTreeSet::new(), &texts()), 0);
    assert_eq!(kept, request());
}

/// 文件名照模板的规矩转义：伪造不了标签。
#[test]
fn the_file_name_is_escaped() {
    let said = texts().file_missing("<x>\".txt").expect("出厂的有");
    assert!(!said.contains('<') && !said.contains('"'), "{said}");
}

/// 问存处的：user、tool 里的图片、文件，模型看不看得了图都算；assistant 里的驱动不发，不算。
#[test]
fn only_attachments_in_user_and_tool_messages_are_referenced() {
    let mut asked = request();
    asked.messages.push(Message::Assistant {
        blocks: vec![image(b"in a reply", "image/png")],
    });
    let expected: BTreeSet<ContentHash> = [PNG, JPEG, PDF, NOTES]
        .into_iter()
        .map(ContentHash::of)
        .collect();
    assert_eq!(referenced(&asked), expected);
}
