//! `blob.get` 读人格目录里的图（施工 P-20，`internal/blueprint/personas.md`「主题色、背景图」）：`persona.background` 交的 `blob`
//! 是人格目录里那一张的内容哈希，背景不再另存进共用的存处（几十 MiB 的视频不存两份）。共用的存处里找不到时照这里找：各个人格现在
//! 的头像、背景图、深色背景图，哈希照人格图片的缓存（`glance.rs`，不每次整份读）。找到的那一张记一下，下一块不再挨个找。

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use miyu_kernel::id::ContentHash;
use miyu_store::personas::Personas;

use super::glance;
use super::picture::Picture;

/// 上一次找到的：哈希和位置。
static LAST: Mutex<Option<(ContentHash, PathBuf)>> = Mutex::new(None);

/// 内容是 `hash` 的那张人格的图在哪；没有的是空的。`state` 是人格图片的缓存目录。
pub(crate) fn locate(personas: &Personas, state: &Path, hash: &ContentHash) -> Option<PathBuf> {
    let same =
        |path: &Path| glance::look(state, path, false).is_some_and(|seen| &seen.hash == hash);
    let last = LAST.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if let Some((known, path)) = last
        && &known == hash
        && same(&path)
    {
        return Some(path);
    }
    for id in personas.ids() {
        let Ok(found) = personas.find(&id) else {
            continue;
        };
        for picture in [
            Picture::Avatar,
            Picture::Background,
            Picture::BackgroundDark,
        ] {
            if let Some(path) = picture.of(&found)
                && same(path)
            {
                let path = path.to_path_buf();
                *LAST.lock().unwrap_or_else(PoisonError::into_inner) =
                    Some((hash.clone(), path.clone()));
                return Some(path);
            }
        }
    }
    None
}

/// 读 `path` 从 `offset` 起最多 `length` 个字节，和整个多大（同 `blob.get` 的读法：过了结尾的是空的）。
///
/// # Errors
///
/// 打不开、读不了。
pub(crate) fn read_range(path: &Path, offset: u64, length: u64) -> std::io::Result<(Vec<u8>, u64)> {
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    let mut data = Vec::new();
    if offset < size {
        file.seek(SeekFrom::Start(offset))?;
        file.take(length).read_to_end(&mut data)?;
    }
    Ok((data, size))
}
