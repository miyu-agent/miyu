//! 认一个附件是什么（`internal/blueprint/protocol.md` 的 `blob.put` 第 4 条）：照内容，不看扩展名。`blob.put` 存之前认一遍，
//! `session.send` 造块之前照同一份代码再认一遍：进到会话里的块，宽高、媒体类型都是核心自己量的。她发给别的会话、交代
//! 子代理时带的附件（施工 C-9，`internal/blueprint/tools/send_message.md`）也照它认：施工 C-9 从协议端点挪到这里共用。
//!
//! - 四种图之一、量得出宽高的是图片，媒体类型照认出的（`miyu_tool::picture`，和 `read` 同一套）。上限分两道（施工 IMG-1）：
//!   存（[`fit`]：`blob.put`、分块上传）照存着的上限，5 MiB、每边 8000，超了的缩、缩不了的不收（施工 I-S）；动图（施工 P-19）
//!   缩了只剩第一帧，存的时候照附件的上限 [`LIMIT`] 原样收；进会话
//!   （[`fit_sent`]：`session.send` 造块、她带的附件）另外把每边超过 2000 的缩到 2000，那是给模型的上限。
//! - 别的都是文件。开头是 `%PDF-` 的是 PDF。
//! - 别的文件，头写了媒体类型的照写的，只是写成 PDF、图片的不算：驱动照媒体类型把 PDF 当 PDF 发、照块的种类把图当图
//!   发，内容不是却写成了，供应商会拒，这个会话以后的请求都跟着失败。没写、不算的，文本是 `text/plain`（和驱动认
//!   文本文件是同一条，`miyu_drivers::text_file`），别的 `application/octet-stream`。

use miyu_drivers::text_file;
use miyu_kernel::id::{FileName, MediaType, SourcePath};

use crate::picture;

/// 一个附件最多几个字节：20 MiB（`04-核心协议.md` 第十一节）。`blob.put`、分块上传的 `size`、她带的附件（施工 C-9）都照它。
pub const LIMIT: u64 = 20 * 1024 * 1024;

/// 人格的动图、视频背景最多几个字节：100 MiB（施工 P-20，`internal/blueprint/personas.md`「主题色、背景图」）。和附件的 [`LIMIT`]
/// 分开：只有写明用途的上传（`blob.open` 的 `purpose`）照它收，会话附件照旧 20 MiB。主人 1080p60 的录屏 8 秒就 32 MB（2026-12-12
/// 实测），20 MiB 放不下几秒。
pub const BACKGROUND_LIMIT: u64 = 100 * 1024 * 1024;

/// 她带的一个附件（施工 C-9）：工具照她的权限读好、认好，交给端口存成 blob、造成块。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attached {
    /// 文件名：真实位置的最后一段。
    pub name: FileName,
    /// 原来在本机的哪儿：真实的位置，模型看不了这个附件时占位那一句带上它。写不成路径的写法（太长、有控制字符）的没有。
    pub path: Option<SourcePath>,
    /// 内容。
    pub bytes: Vec<u8>,
    /// 认出来的。
    pub kind: Kind,
}

/// 认出来的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// 图片：媒体类型、宽、高，都是量出来的。
    Image {
        /// 例如 `image/png`。
        media_type: MediaType,
        /// 宽，像素。
        width: u32,
        /// 高，像素。
        height: u32,
    },
    /// 文件。
    File {
        /// 媒体类型。
        media_type: MediaType,
    },
}

/// 图片超了存着的上限：超过 5 MiB，或者哪一边超过 8000 像素（[`fit`]、[`fit_sent`] 是超了又缩不了）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooBig;

/// PDF 的媒体类型：驱动只认这一种写法（`drivers/openai-chat.md` 第 9 条）。
const PDF: &str = "application/pdf";

/// 认 `bytes` 是什么；`given` 是头写的媒体类型。
///
/// # Errors
///
/// 是图片、却超了上限。
pub fn kind(bytes: &[u8], given: Option<MediaType>) -> Result<Kind, TooBig> {
    let head = &bytes[..bytes.len().min(picture::HEAD)];
    if let Some(found) = picture::kind(head)
        && let Some((width, height)) = picture::measure(bytes)
    {
        // 动图（施工 P-19）照背景的上限认（施工 P-20）：缩了只剩第一帧，所以存的时候不缩，进会话时照旧缩（[`fit_sent`]）。存着的
        // 背景可以到 100 MiB，再认一遍时不当太大；新上传的附件本来就过不了 20 MiB 那一道。
        let fits = if picture::animated(bytes) {
            bytes.len() as u64 <= BACKGROUND_LIMIT
                && width <= picture::STORED_SIDE
                && height <= picture::STORED_SIDE
        } else {
            picture::stored_fits(bytes.len() as u64, width, height)
        };
        if !fits {
            return Err(TooBig);
        }
        return Ok(Kind::Image {
            media_type: media(found),
            width,
            height,
        });
    }
    if bytes.starts_with(b"%PDF-") {
        return Ok(Kind::File {
            media_type: media(PDF),
        });
    }
    let named = given.filter(|given| {
        let given = given.as_str();
        given != PDF && !given.starts_with("image/")
    });
    let media_type = named.unwrap_or_else(|| match text_file::is_text(bytes) {
        true => media("text/plain"),
        false => media("application/octet-stream"),
    });
    Ok(Kind::File { media_type })
}

/// 存进去的那一份（[`fit`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fitted {
    /// 存进去的内容：没缩的是原来的。
    pub bytes: Vec<u8>,
    /// 认出来的（缩了的照缩完的）。
    pub kind: Kind,
    /// 缩过的：原来的宽、高。
    pub shrunk_from: Option<(u32, u32)>,
}

/// 存（`blob.put`、分块上传）：同 [`kind`]，超了存着的上限（5 MiB、每边 8000）的图先缩（施工 I-S，[`picture::shrink()`]），
/// 别的一个字节不动。`blob.put` 是通用的存处，人格的背景图（每边 4096）也经它存，所以这里不照给模型的每边 2000 缩：进会话时
/// 再照 [`fit_sent`] 缩（施工 IMG-1）。
///
/// # Errors
///
/// 是图片、超了存着的上限，又缩不了（解不开、缩到最小还超）。
pub fn fit(bytes: Vec<u8>, given: Option<MediaType>) -> Result<Fitted, TooBig> {
    match kind(&bytes, given) {
        Ok(kind) => Ok(kept(bytes, kind)),
        Err(TooBig) => shrunk(&bytes).ok_or(TooBig),
    }
}

/// 进会话（`session.send` 造块、她带的附件，施工 IMG-1）：同 [`fit`]，另外超了给模型的上限（[`picture::fits`]：每边 2000）的
/// 图也缩；没超的一个字节不动。图跟着对话每次都发：一次请求里的图超过 20 张时，Anthropic 每边只收 3000。哪一边超过 2000、
/// 又解不开的照存着的上限认，照原样收：以前收下的附件不拒（发请求时执行器再试一次，缩不了照原图发）。
///
/// # Errors
///
/// 是图片、超了存着的上限，又缩不了。
pub fn fit_sent(bytes: Vec<u8>, given: Option<MediaType>) -> Result<Fitted, TooBig> {
    let found = fit(bytes, given)?;
    match found.kind {
        Kind::Image { width, height, .. }
            if !picture::fits(found.bytes.len() as u64, width, height) =>
        {
            Ok(shrunk(&found.bytes).unwrap_or(found))
        }
        _ => Ok(found),
    }
}

/// 原样收的。
fn kept(bytes: Vec<u8>, kind: Kind) -> Fitted {
    Fitted {
        bytes,
        kind,
        shrunk_from: None,
    }
}

/// 缩到给模型的上限以内的那一份；解不开、缩到最小还超的是空的。
fn shrunk(bytes: &[u8]) -> Option<Fitted> {
    let from = picture::measure(bytes);
    let shrunk = picture::shrink(bytes)?;
    Some(Fitted {
        kind: Kind::Image {
            media_type: media(shrunk.media_type),
            width: shrunk.width,
            height: shrunk.height,
        },
        bytes: shrunk.bytes,
        shrunk_from: from,
    })
}

/// 代码里写死的几种媒体类型，都合写法。
fn media(text: &str) -> MediaType {
    MediaType::parse(text).expect("写死的媒体类型合写法")
}

#[cfg(test)]
mod tests;
