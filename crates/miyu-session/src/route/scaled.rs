//! 发请求时把日志里的大图换成缩好的那一份（施工 IMG-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 7 款）。
//!
//! Anthropic 一次请求里的图超过 20 张时每边只收 3000 像素，超了整个请求 400；IMG-1 以前图每边收到 8000，日志里逐字节回放的
//! 原图跨过 20 张以后每次请求都 400，摘要请求也带着它们。新进来的图已经缩到每边 2000（`miyu_tool::picture`），日志里已经有的
//! 在这里换：
//!
//! - 哪一边超过 [`IMAGE_SIDE`] 的图块，blob、媒体类型、宽、高换成缩好的那一份；名字、原来的路径不动。不看一共几张：只在超过
//!   20 张时才换的话，跨过 20 张那一刻前缀变一次。
//! - 缩好的只算一次：存成 blob、记下原图对它（[`Blobs::keep_scaled`]），以后照记下的发同一份字节，不重新解码。
//! - 一张大图都没有的请求（几乎全部）不拷、不跳阻塞线程，发出去的字节和以前一个都不差。
//! - 缩不了的（原图取不出来、解不开）照原图发，记一行运行日志：和以前一样，取不出来的照旧由编码报缺了哪一个。
//! - 原图不删不改；日志不改，界面照旧显示原图。看不了图的端点不换：图不发，发的是替它看的转述，照原图的 blob 找。
//!
//! 内置驱动和扩展驱动都在编码前经这里（`route/exchange.rs`），主请求、旁路请求（摘要、标题、替它看的图）、一次性的都一样。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use miyu_kernel::block::{Block, IMAGE_SIDE};
use miyu_kernel::id::{ContentHash, MediaType};
use miyu_kernel::request::{Message, Request};
use miyu_store::blob::{Blobs, Scaled};
use miyu_tool::picture;

use crate::TARGET;
use crate::blocking::blocking;

/// 请求 `request` 里哪一边超过 [`IMAGE_SIDE`] 的图换成缩好的那一份，交回换过的；一张都没有的、都缩不了的原样交回。
pub(super) async fn scaled<'a>(request: Cow<'a, Request>, blobs: &Blobs) -> Cow<'a, Request> {
    let big = big(&request);
    if big.is_empty() {
        return request;
    }
    let blobs = blobs.clone();
    let found = blocking(move || found(&blobs, big)).await;
    if found.is_empty() {
        return request;
    }
    let mut request = request.into_owned();
    replace(&mut request, &found);
    Cow::Owned(request)
}

/// 请求里哪一边超过 [`IMAGE_SIDE`] 的图的 blob。
fn big(request: &Request) -> BTreeSet<ContentHash> {
    request
        .messages
        .iter()
        .flat_map(blocks)
        .filter_map(|block| match block {
            Block::Image(image) if image.width > IMAGE_SIDE || image.height > IMAGE_SIDE => {
                Some(image.blob.clone())
            }
            _ => None,
        })
        .collect()
}

/// 每一张大图缩好的那一份：缩不了的不在里面。碰磁盘，在阻塞线程里调。
fn found(blobs: &Blobs, big: BTreeSet<ContentHash>) -> BTreeMap<ContentHash, Scaled> {
    big.into_iter()
        .filter_map(|from| Some((from.clone(), scale(blobs, &from)?)))
        .collect()
}

/// 原图 `from` 缩好的那一份：记过、缩好的 blob 也还在的照记下的；没记过的（或者缩好的 blob 没了）照原图缩一遍、存、记下。
/// 原图取不出来、解不开的是空的。
fn scale(blobs: &Blobs, from: &ContentHash) -> Option<Scaled> {
    if let Some(kept) = blobs.scaled(from, IMAGE_SIDE)
        && blobs.check(&kept.blob).is_ok()
    {
        return Some(kept);
    }
    let bytes = match blobs.get(from) {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::warn!(target: TARGET, blob = %from, error = %error, "big image not scaled");
            return None;
        }
    };
    let Some(shrunk) = picture::shrink(&bytes) else {
        tracing::warn!(target: TARGET, blob = %from, error = "not decodable", "big image not scaled");
        return None;
    };
    let media_type = MediaType::parse(shrunk.media_type).ok()?;
    let blob = match blobs.put(&shrunk.bytes) {
        Ok(blob) => blob,
        Err(error) => {
            tracing::warn!(target: TARGET, blob = %from, error = %error, "big image not scaled");
            return None;
        }
    };
    let scaled = Scaled {
        blob,
        media_type,
        width: shrunk.width,
        height: shrunk.height,
    };
    // 记不下的这一次照样用：缩好的已经存了，下一次再缩一遍、再记。
    if let Err(error) = blobs.keep_scaled(from, IMAGE_SIDE, &scaled) {
        tracing::warn!(target: TARGET, blob = %from, error = %error, "scaled image not kept");
    }
    Some(scaled)
}

/// 照 `found` 把请求里的大图换成缩好的那一份。
fn replace(request: &mut Request, found: &BTreeMap<ContentHash, Scaled>) {
    for message in &mut request.messages {
        let (Message::User { blocks }
        | Message::Assistant { blocks }
        | Message::Tool { blocks, .. }) = message;
        for block in blocks {
            if let Block::Image(image) = block
                && let Some(scaled) = found.get(&image.blob)
            {
                image.blob = scaled.blob.clone();
                image.media_type = scaled.media_type.clone();
                image.width = scaled.width;
                image.height = scaled.height;
            }
        }
    }
}

/// 一条消息的内容块。
fn blocks(message: &Message) -> &[Block] {
    match message {
        Message::User { blocks } | Message::Assistant { blocks } | Message::Tool { blocks, .. } => {
            blocks
        }
    }
}

#[cfg(test)]
mod tests;
