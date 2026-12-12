//! 人格背景的暂存（施工 P-20，`internal/blueprint/personas.md`「主题色、背景图」）：写明用途的分块上传（`blob.open` 的 `purpose`）
//! 收齐了不进共用的存处，改名成 `tmp/background-<哈希>`，只给 `persona.set` 用；用掉了删，没用掉的放一阵再删
//! （[`Blobs::clear_staged_backgrounds`]）。共用的存处里的 blob 可能被会话、附件引用着，回收不碰它们。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use miyu_kernel::id::ContentHash;

use super::{Blobs, TMP};
use crate::durable::discard;

/// 暂存的背景的名字开头。
const BACKGROUND: &str = "background-";

impl Blobs {
    /// 一份暂存的背景在哪：`tmp/background-<哈希>`。
    fn staged_path(&self, hash: &ContentHash) -> PathBuf {
        self.dir
            .join(TMP)
            .join(format!("{BACKGROUND}{}", hash.hex()))
    }

    /// 收齐了的背景上传改名成暂存（`hash` 是边写边算好的）；同一份内容已经暂存着的，删掉这一份、刷新那一份的时刻。
    ///
    /// # Errors
    ///
    /// 改不了名。
    pub fn stage_background(&self, path: &Path, hash: &ContentHash) -> io::Result<()> {
        let dest = self.staged_path(hash);
        if dest.is_file() {
            discard(path);
            return fs::File::options()
                .write(true)
                .open(&dest)?
                .set_modified(SystemTime::now());
        }
        fs::rename(path, dest)
    }

    /// 暂存着的这一份背景：没有的是空的。
    #[must_use]
    pub fn staged_background(&self, hash: &ContentHash) -> Option<PathBuf> {
        let path = self.staged_path(hash);
        path.is_file().then_some(path)
    }

    /// 用掉了：删掉这一份暂存。删不掉的留着，过一阵照 [`Blobs::clear_staged_backgrounds`] 删。
    pub fn drop_staged_background(&self, hash: &ContentHash) {
        discard(&self.staged_path(hash));
    }

    /// 删掉放了超过 `older` 还没用的暂存背景，交回删了几个；`tmp/` 还没有的是 0。单个删不掉的跳过。
    ///
    /// # Errors
    ///
    /// 读不了 `tmp/`（不是「没有这个目录」的那种）。
    pub fn clear_staged_backgrounds(&self, older: Duration) -> io::Result<usize> {
        let entries = match fs::read_dir(self.dir.join(TMP)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(error),
        };
        let mut removed = 0;
        for entry in entries.flatten() {
            let ours = entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(BACKGROUND));
            let stale = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|at| at.elapsed().ok())
                .is_some_and(|age| age >= older);
            if ours && stale && fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }
}
