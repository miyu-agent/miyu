//! 一张人格的图是哪种格式、照哪一道上限（施工 P-19，`internal/blueprint/personas.md`「主题色、背景图」）：头像照旧只收静态的
//! PNG、JPEG、WebP；背景图另收动图（GIF、动态 WebP、APNG）和视频（MP4、WebM）。动图、视频的上限是背景的上限
//! （[`BACKGROUND_LIMIT`]，100 MiB，施工 P-20），静态图照旧 5 MiB。视频不解码，只认文件头。

use serde_json::{Value, json};

use miyu_tool::attachment::BACKGROUND_LIMIT;
use miyu_tool::picture::{self, animated, video};

use super::Picture;
use crate::refusal::Refusal;

/// 认出来、查过上限的一张：存成什么扩展名。`head` 是开头（最多 5 MiB：静态图整张都在里面），`size` 是整个多大（施工 P-20：
/// 不整份读进内存）。
pub(super) fn format(picture: Picture, head: &[u8], size: u64) -> Result<&'static str, Refusal> {
    let background = picture != Picture::Avatar;
    if let Some(found) = video(head) {
        if !background {
            return Err(picture.not_image());
        }
        if size > BACKGROUND_LIMIT {
            return Err(picture.too_big(json!({"bytes": size, "max_bytes": BACKGROUND_LIMIT})));
        }
        return Ok(if found == "video/webm" { "webm" } else { "mp4" });
    }
    let (Some(media_type), Some((width, height))) = (picture::kind(head), picture::measure(head))
    else {
        return Err(picture.not_image());
    };
    let extension = match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" if background => "gif",
        _ => return Err(picture.not_image()),
    };
    let moving = background && (extension == "gif" || animated(head));
    let max_bytes = if moving {
        BACKGROUND_LIMIT
    } else {
        picture.max_bytes() as u64
    };
    let max_side = picture.max_side();
    if size > max_bytes || width > max_side || height > max_side {
        return Err(picture.too_big(measured(size, width, height, max_bytes, max_side)));
    }
    Ok(extension)
}

/// 太大时 `data` 带的：量到的和上限。
fn measured(bytes: u64, width: u32, height: u32, max_bytes: u64, max_side: u32) -> Value {
    json!({
        "bytes": bytes,
        "width": width,
        "height": height,
        "max_bytes": max_bytes,
        "max_side": max_side,
    })
}

/// 照文件名的扩展名的媒体类型（读回去时给头）。
pub(super) fn media_of(extension: Option<&str>) -> &'static str {
    match extension {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "image/jpeg",
    }
}
