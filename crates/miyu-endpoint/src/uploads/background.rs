//! 人格背景的上传收尾（施工 P-20，`internal/blueprint/personas.md`「主题色、背景图」）：最大 100 MiB，不整份读进内存。只读开头认
//! 是图（量宽高）还是别的（视频照文件头认媒体类型），不缩；改名成背景的暂存（[`Blobs::stage_background`]），不进共用的存处。
//! 是不是合规矩的背景由 `persona.set` 查（`personas/picture/format.rs`）。

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use miyu_kernel::id::{ContentHash, FileName, MediaType};
use miyu_store::blob::Blobs;
use miyu_tool::attachment::Kind;
use miyu_tool::picture;

use super::TARGET;
use crate::attach;
use crate::refusal::Refusal;

/// `blob.open` 的 `purpose` 认的那一种。
pub(super) const PURPOSE: &str = "persona_background";

/// 认格式读开头多少字节：APNG 的 `acTL`、各种图的宽高都在这里面。
const HEAD: u64 = 64 * 1024;

/// 暂存的背景放多久还没用就删。
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// 删掉放久了还没用的暂存背景（开新的背景上传时顺手扫）。扫不了的记一行，不耽误这一次上传。
pub(super) fn sweep(blobs: &Blobs) {
    if let Err(error) = blobs.clear_staged_backgrounds(STALE) {
        tracing::warn!(target: TARGET, error = %error, "staged backgrounds not cleared");
    }
}

/// 收齐了：读开头认，改名成暂存；回应同 `blob.put`。没成的扔掉暂存文件。
pub(super) fn finish(
    blobs: &Blobs,
    path: &Path,
    hash: &ContentHash,
    name: &FileName,
    given: Option<MediaType>,
) -> Result<Value, Refusal> {
    let outcome = head(path).and_then(|head| {
        blobs.stage_background(path, hash)?;
        Ok(head)
    });
    match outcome {
        Ok(head) => Ok(attach::reply(hash, name, kind(&head, given))),
        Err(error) => {
            tracing::warn!(target: TARGET, error = %error, "background upload not stored");
            blobs.discard_upload(path);
            Err(Refusal::INTERNAL)
        }
    }
}

/// 文件开头 [`HEAD`] 个字节。
fn head(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::new();
    std::fs::File::open(path)?
        .take(HEAD)
        .read_to_end(&mut head)?;
    Ok(head)
}

/// 照开头认：四种图之一、量得出宽高的是图片；视频照文件头的媒体类型；别的照头写的，没写的是 `application/octet-stream`。
fn kind(head: &[u8], given: Option<MediaType>) -> Kind {
    let image = picture::kind(head).zip(picture::measure(head));
    if let Some((found, (width, height))) = image {
        return Kind::Image {
            media_type: media(found),
            width,
            height,
        };
    }
    let media_type = picture::video(head)
        .map(media)
        .or(given)
        .unwrap_or_else(|| media("application/octet-stream"));
    Kind::File { media_type }
}

/// 写死的几种媒体类型，都合写法。
fn media(text: &str) -> MediaType {
    MediaType::parse(text).expect("写死的媒体类型合写法")
}
