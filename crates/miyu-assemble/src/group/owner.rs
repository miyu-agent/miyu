//! 群会话里没有平台消息的主人那一句（施工 VL-5，`internal/blueprint/kernel/request.md`「群里的一行」）：人的头在能当主人操作的
//! 场所会话里不带 `as` 说的话（`venues.md`「主人的头在场所会话里」），记成外部身份带 `owner`，没有 `venue` 那一块。以前它落到
//! 原样的正文，夹在一行行 `[12:00] 观众A [msg=1]: …` 中间，她分不出是谁说的。
//!
//! 写成一行：`[时:分] <平台身份> (owner): 内容`，没有 `[msg=…]`；钟点、正文的去空白、截断、转义同一般的一行，字以外的块照旧接在
//! 后面。只认带 `owner` 的外部身份、不是斜杠命令展开的（`command` 是空的）、不是 `!` 命令的：命令模板、MCP 提示词、点名技能
//! 展开的正文以前就照原样写，旧日志里有，换写法会改旧请求的字节；别的 `by`（定时、别的 harness、别的会话、子代理回报、
//! 不是主人的外部身份、本人）也照旧。

use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{Event, MessageUser};
use miyu_kernel::origin::By;

use super::{head, named, text_of};
use crate::texts::GroupChat;

/// `message`（`by` 说的、没有 `venue` 的）在群会话里写不写成主人那一行。
pub(crate) fn speaks(by: &By, message: &MessageUser) -> bool {
    message.command.is_none()
        && !message.shell
        && matches!(by, By::External(external) if external.owner)
}

/// 主人那一行（[`speaks`] 认了的 `event`），后面接着字以外的块。发的人照没有名字的一般一行写：转义过的平台身份加 ` (owner)`。
pub(crate) fn line(event: &Event, blocks: Vec<Block>, texts: &GroupChat) -> Vec<Block> {
    let (words, rest): (Vec<Block>, Vec<Block>) = blocks
        .into_iter()
        .partition(|block| matches!(block, Block::Text(_)));
    let mut line = head::unnumbered(
        &event.at.local_clock(texts.offset),
        &named(&event.by, None, false),
    );
    line.push_str(&text_of(&words).unwrap_or_else(|| texts.no_text.clone()));
    let mut out = vec![Block::Text(Text::new(line))];
    out.extend(rest);
    out
}

#[cfg(test)]
mod tests;
