//! 一张人格的图是哪种格式、照哪一道上限（施工 P-19，`internal/blueprint/personas.md`「主题色、背景图」）：头像照旧只收静态的
//! PNG、JPEG、WebP；背景图另收动图（GIF、动态 WebP、APNG）和视频（MP4、WebM）。动图、视频的上限是附件的上限
//! （[`miyu_tool::attachment::LIMIT`]，20 MiB）：头只能经 blob 交图，再大的本来就传不上来。视频不解码，只认文件头。

use serde_json::{Value, json};

use miyu_kernel::id::MediaType;
use miyu_tool::attachment::LIMIT;
use miyu_tool::picture::{animated, video};

use super::Picture;
use crate::refusal::Refusal;

/// 认出来、查过上限的一张：存成什么扩展名。
pub(super) fn format(
    picture: Picture,
    bytes: &[u8],
    image: Option<(MediaType, u32, u32)>,
) -> Result<&'static str, Refusal> {
    let background = picture != Picture::Avatar;
    let Some((media_type, width, height)) = image else {
        let found = video(bytes)
            .filter(|_| background)
            .ok_or(picture.not_image())?;
        if bytes.len() as u64 > LIMIT {
            return Err(picture.too_big(json!({"bytes": bytes.len(), "max_bytes": LIMIT})));
        }
        return Ok(if found == "video/webm" { "webm" } else { "mp4" });
    };
    let extension = match media_type.as_str() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" if background => "gif",
        _ => return Err(picture.not_image()),
    };
    let moving = background && (extension == "gif" || animated(bytes));
    let max_bytes = if moving {
        LIMIT
    } else {
        picture.max_bytes() as u64
    };
    let max_side = picture.max_side();
    if bytes.len() as u64 > max_bytes || width > max_side || height > max_side {
        return Err(picture.too_big(measured(bytes.len(), width, height, max_bytes, max_side)));
    }
    Ok(extension)
}

/// 太大时 `data` 带的：量到的和上限。
fn measured(bytes: usize, width: u32, height: u32, max_bytes: u64, max_side: u32) -> Value {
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
