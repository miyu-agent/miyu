//! 什么算一张图（施工 4-13 定在 `read` 里，施工 3-9 三补挪到这里共用）：工具读到的、人附上的，都照这一套认
//! （`internal/blueprint/tools/read.md`「读图片」，`internal/blueprint/protocol.md` 的 `blob.put`）。
//!
//! 看开头的字节认格式，不看扩展名；只认 DeepSeek 收的四种。量宽高只看文件头，不解码。上限取几家接口里最严的：图跟着
//! 对话每次都发出去，一张被供应商拒掉的图，会让这个会话以后的请求都失败，所以超了的进来时就处理：施工 I-S 起先缩到上限以内
//! （[`shrink()`]），缩不了的才拦下。
//!
//! 上限分两道（施工 IMG-1）：新进来的照 [`fits`]（每边 [`MAX_SIDE`]，超了缩）；已经存着的 blob 再认一遍（`session.send` 造块、
//! `model.call` 的图）照 [`stored_fits`]（每边 [`STORED_SIDE`]，IMG-1 以前的上限），不把以前收下的附件拒掉：它们发请求时由
//! 执行器换成缩好的那一份（`miyu-session` 的 `route/scaled.rs`）。

/// 认格式要看开头几个字节。
pub const HEAD: usize = 12;
/// 一张图最多几个字节：5 MiB。几家接口里最严的（Anthropic 5 MB）。
pub const MAX_BYTES: u64 = 5 * 1024 * 1024;
/// 新进来的图每边最多几个像素：2000（施工 IMG-1，[`miyu_kernel::block::IMAGE_SIDE`]）。Anthropic 一次请求里的图超过 20 张时
/// 每边只收 3000（官方文档写 2000），平时 8000；DeepSeek 8192。
pub const MAX_SIDE: u32 = miyu_kernel::block::IMAGE_SIDE;
/// 已经存着的图再认一遍时每边容忍几个像素：8000，IMG-1 以前新进来的上限。
pub const STORED_SIDE: u32 = 8000;

/// 开头的字节是哪种图：交回媒体类型。不是 PNG、JPEG、GIF、WebP 的是空的（DeepSeek 只收这四种；BMP、TIFF、HEIC
/// 这些照旧不当图）。
pub fn kind(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if head.len() >= HEAD && head.starts_with(b"RIFF") && head[8..12] == *b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// 量宽高，像素：只看文件头，不解码。量不出的（头坏了、截断了、放不进 `u32` 的）是空的：量不出尺寸的不当图片
/// （`03-事件模型.md` 第四节）。
pub fn measure(bytes: &[u8]) -> Option<(u32, u32)> {
    let size = imagesize::blob_size(bytes).ok()?;
    Some((
        u32::try_from(size.width).ok()?,
        u32::try_from(size.height).ok()?,
    ))
}

/// 新进来的这么大的图原样收不收：不超过 [`MAX_BYTES`] 个字节、每边不超过 [`MAX_SIDE`] 个像素的原样收，正好在线上的也收；
/// 超了的先缩（[`shrink()`]）。
pub fn fits(bytes: u64, width: u32, height: u32) -> bool {
    bytes <= MAX_BYTES && width <= MAX_SIDE && height <= MAX_SIDE
}

/// 已经存着的这么大的图再认一遍时认不认（施工 IMG-1）：不超过 [`MAX_BYTES`] 个字节、每边不超过 [`STORED_SIDE`] 个像素的认。
pub fn stored_fits(bytes: u64, width: u32, height: u32) -> bool {
    bytes <= MAX_BYTES && width <= STORED_SIDE && height <= STORED_SIDE
}

mod motion;
#[cfg(any(test, feature = "testkit"))]
pub mod samples;
mod shrink;

pub use motion::{animated, video};

pub use shrink::{DECODE_LIMIT, Encoding, Shrunk, shrink, shrink_as};

#[cfg(test)]
mod tests;
