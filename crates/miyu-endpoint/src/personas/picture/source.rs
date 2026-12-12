//! 换上的那一张从哪来（施工 P-20，`internal/blueprint/personas.md`「主题色、背景图」）：写明用途传上来的背景在暂存里
//! （[`Blobs::staged_background`]），别的在共用的存处里。查格式只读开头（最多 [`MAX_BYTES`]：静态图整张都在里面，动图、视频只看头），
//! 写进人格目录照文件拷，不把几十 MiB 读进内存。

use std::io::Read;
use std::path::PathBuf;

use miyu_kernel::id::ContentHash;
use miyu_store::blob::{BlobError, Blobs};
use miyu_tool::picture::MAX_BYTES;

use crate::refusal::Refusal;

/// 找到的那一张：在哪，是不是暂存的背景（用掉了要删）。
pub(crate) struct Source {
    pub(super) path: PathBuf,
    pub(super) hash: ContentHash,
    pub(super) staged: bool,
}

/// 照哈希找：先暂存的背景，再共用的存处；都没有的 `unknown_attachment`。
pub(super) fn locate(blobs: &Blobs, hash: ContentHash) -> Result<Source, Refusal> {
    if let Some(path) = blobs.staged_background(&hash) {
        return Ok(Source {
            path,
            hash,
            staged: true,
        });
    }
    blobs.check(&hash).map_err(|error| match error {
        BlobError::Missing(_) => Refusal::UNKNOWN_ATTACHMENT,
        error => {
            tracing::warn!(target: super::TARGET, error = %error, "persona picture not read");
            Refusal::INTERNAL
        }
    })?;
    Ok(Source {
        path: blobs.path(&hash),
        hash,
        staged: false,
    })
}

/// 开头最多 [`MAX_BYTES`] 个字节和整个多大。
pub(super) fn peek(source: &Source) -> Result<(Vec<u8>, u64), Refusal> {
    let read = || -> std::io::Result<(Vec<u8>, u64)> {
        let file = std::fs::File::open(&source.path)?;
        let size = file.metadata()?.len();
        let mut head = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut head)?;
        Ok((head, size))
    };
    read().map_err(|error| {
        tracing::warn!(target: super::TARGET, kind = ?error.kind(), "persona picture not read");
        Refusal::INTERNAL
    })
}
