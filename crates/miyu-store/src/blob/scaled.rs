//! 缩好的图记在哪（施工 IMG-1，`internal/blueprint/store.md` 第 9 条第 7 款）：日志里哪一边超过上限的大图，执行器发请求时换成
//! 缩好的那一份（`miyu-session` 的 `route/scaled.rs`）。原图是哪一个、缩好的是哪一个，记在
//! `blobs/scaled-<边长>/<前两位>/<64 位>`，一张原图一份 JSON：缩好的 blob、媒体类型、宽、高。
//!
//! - 只缩一次：以后每次请求照记下的发同一份字节。每次现缩不行：`image` 升级会让编出来的 JPEG 字节变，请求的前缀跟着断，
//!   缓存不命中。
//! - 跟着 blob 走，整台机器一份：缩出来的只看原图的内容，同一张图在几个会话里只缩一次。边长写进目录名：上限改了，以前缩的
//!   不会被当成新上限的那一份。
//! - 平常不强制写盘（施工 IO-1，第 4 条第 7 款）：断电丢了的、缩好的 blob 没了的，下次照原图再缩一遍、再记。
//! - 原图不删不改，界面照旧显示原图。

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use miyu_kernel::id::{ContentHash, MediaType};

use super::{Blobs, TMP, settle, temp_name};
use crate::durable::{create_dir, create_temp, discard};

/// 一张原图缩好的那一份。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scaled {
    /// 缩好的内容存成的 blob。
    pub blob: ContentHash,
    /// 缩好的媒体类型：`image/jpeg` 或 `image/png`。
    pub media_type: MediaType,
    /// 缩好的宽，像素。
    pub width: u32,
    /// 缩好的高，像素。
    pub height: u32,
}

impl Blobs {
    /// 原图 `from` 缩到每边不超过 `side` 的那一份，记过的才有。没记过的、那一份读不了、写法不对的都是空的：调的一方照没缩过
    /// 再缩一遍。
    pub fn scaled(&self, from: &ContentHash, side: u32) -> Option<Scaled> {
        let text = fs::read(self.scaled_path(from, side)).ok()?;
        serde_json::from_slice(&text).ok()
    }

    /// 记下原图 `from` 缩到每边不超过 `side` 的那一份是 `scaled`：先写进 `tmp/` 里的临时文件，再改名，不强制写盘（施工
    /// IO-1）。已经记过的盖掉。
    ///
    /// # Errors
    ///
    /// 建不了目录、写不进、改不了名。
    pub fn keep_scaled(&self, from: &ContentHash, side: u32, scaled: &Scaled) -> io::Result<()> {
        let text = serde_json::to_vec(scaled).map_err(io::Error::other)?;
        let tmp = self.dir.join(TMP);
        create_dir(&tmp)?;
        let (temp, mut file) = create_temp(&tmp, temp_name)?;
        let written = file.write_all(&text);
        // 关上再改名：Windows 上开着的文件改不了名。
        drop(file);
        let path = self.scaled_path(from, side);
        let kept = written
            .and_then(|()| path.parent().map_or(Ok(()), create_dir))
            .and_then(|()| settle(&temp, &path));
        if kept.is_err() {
            discard(&temp);
        }
        kept
    }

    /// 原图 `from` 缩到每边 `side` 的那一份记在哪：`scaled-<边长>/<前两位>/<64 位>`。目录名不是两位十六进制，和 blob 的前两位
    /// 目录、`tmp/` 撞不上。
    fn scaled_path(&self, from: &ContentHash, side: u32) -> PathBuf {
        let hex = from.hex();
        self.dir
            .join(format!("scaled-{side}"))
            .join(hex.get(..2).unwrap_or(hex))
            .join(hex)
    }
}

#[cfg(test)]
mod tests;
