//! blob 没了的图片、文件换成的两句（施工 BL-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款）：随核心附带的字，
//! 存进策略快照的 `core.drivers.blob_missing`；以前造的快照里没有，读成没有；那种会话
//! 发请求时退回资源目录里现在的那两句（`miyu-session` 的 `snapshot::driver_texts`）。

use miyu_drivers::BlobMissingSources;
use serde::{Deserialize, Serialize};

/// 两句，每一格是 `resources/core/drivers/` 下同名（下划线换成 `-`）文件的原文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobMissingTexts {
    /// 图片的，没有字段（`image-missing.txt`）。
    pub image_missing: String,
    /// 文件的，带文件名（`file-missing.txt`）。
    pub file_missing: String,
}

impl BlobMissingTexts {
    /// 交给驱动的原文。
    pub(crate) fn sources(&self) -> BlobMissingSources<'_> {
        BlobMissingSources {
            image_missing: &self.image_missing,
            file_missing: &self.file_missing,
        }
    }
}
