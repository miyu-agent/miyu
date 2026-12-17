//! blob 没了的图片、文件换成一句话（施工 BL-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款，
//! `internal/blueprint/drivers/openai-chat.md` 第 9 条）。
//!
//! 历史只追加：一个图片、文件块引用的 blob 存处里没有了，编码报缺了哪一个、什么都不发，这个会话以后每一次请求都一样失败。
//! 执行器发请求前问存处哪些没有了（「没有」和「读不了」分开，读不了的不交进来），交给 [`replace_missing`] 把那几块换成
//! 一块字，驱动照字编：位置就是原来那一块的位置，三个驱动、扩展提供的驱动都一样。换出来的只看块和占位，blob 一直没有，
//! 每次一样。

use std::collections::BTreeSet;

use miyu_kernel::block::{Block, Text};
use miyu_kernel::id::ContentHash;
use miyu_kernel::request::{Message, Request};

use crate::DriverTexts;

/// 请求 `request` 里引用的图片、文件的 blob：user、tool 消息里的，模型能不能看都算。assistant 里的驱动不发，不算。执行器照它
/// 问存处哪些没有了。
pub fn referenced(request: &Request) -> BTreeSet<ContentHash> {
    request
        .messages
        .iter()
        .filter_map(sent)
        .flatten()
        .filter_map(|block| match block {
            Block::Image(image) => Some(image.blob.clone()),
            Block::File(file) => Some(file.blob.clone()),
            _ => None,
        })
        .collect()
}

/// 把 `request` 里 blob 在 `gone` 里的图片、文件块换成一块字：图片写 [`DriverTexts::image_missing`]，文件写
/// [`DriverTexts::file_missing`]（带文件名）。交回换了几块。占位里没有这两句的（以前造的快照）一块都不换，交回 0：照旧由
/// 编码报缺了哪一个。assistant 里的不动。
pub fn replace_missing(
    request: &mut Request,
    gone: &BTreeSet<ContentHash>,
    texts: &DriverTexts,
) -> usize {
    if gone.is_empty() || !texts.knows_missing() {
        return 0;
    }
    let mut replaced = 0;
    for message in &mut request.messages {
        let (Message::User { blocks } | Message::Tool { blocks, .. }) = message else {
            continue;
        };
        for block in blocks {
            let said = match block {
                Block::Image(image) if gone.contains(&image.blob) => texts.image_missing(),
                Block::File(file) if gone.contains(&file.blob) => {
                    texts.file_missing(file.name.as_str())
                }
                _ => None,
            };
            if let Some(said) = said {
                *block = Block::Text(Text::new(said));
                replaced += 1;
            }
        }
    }
    replaced
}

/// 驱动会发的那几条消息的块：user、tool 的。
fn sent(message: &Message) -> Option<&Vec<Block>> {
    match message {
        Message::User { blocks } | Message::Tool { blocks, .. } => Some(blocks),
        Message::Assistant { .. } => None,
    }
}
