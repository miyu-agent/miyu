//! 分块上传（施工 W-5，`web-module.md`「六、分块上传」）：暂存文件在 `tmp/` 里，叫 `upload-<编号>`，和 [`Blobs::put`] 自己的
//! 临时文件名（`<进程号>-<计数>`）撞不上；`blob.write` 一块一块写进去，`blob.close` 照 [`Blobs::put`] 同一个办法改名进位置。
//! 崩了、被杀留下的，核心起来时照 [`Blobs::clear_uploads`] 清一遍。施工 IO-1 从 `blob.rs` 挪来（那边放不下了）。

use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use miyu_kernel::id::ContentHash;

use super::{Blobs, TMP, UPLOAD, freshen, settle, whole_at};
use crate::durable::{create_dir, discard};

impl Blobs {
    /// 一个分块上传的暂存文件在哪：`tmp/upload-<编号>`（施工 W-5）。
    pub fn upload_path(&self, upload: &str) -> PathBuf {
        self.dir.join(TMP).join(format!("{UPLOAD}{upload}"))
    }

    /// 开一个新的分块上传：建好 `tmp/`，新建它的暂存文件（只许新建），交回在哪（施工 W-5）。`upload`
    /// 撞了名字算不该走到的状态：编号是 `uploads.rs` 现造的，撞上要么是随机数坏了，要么是重用了没清
    /// 掉的编号，两种都往上报成 `io::Error`，不在这里猜。
    ///
    /// # Errors
    ///
    /// 建不了 `tmp/`；这个文件已经在、或者新建不了。
    pub fn create_upload(&self, upload: &str) -> io::Result<PathBuf> {
        let tmp = self.dir.join(TMP);
        create_dir(&tmp)?;
        let path = self.upload_path(upload);
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok(path)
    }

    /// 写一块进暂存文件：从 `offset` 开始写 `data`（施工 W-5，`blob.write`）。重开文件写，不是一直占着：
    /// 一块一个来回，之间可以隔好一会儿。
    ///
    /// # Errors
    ///
    /// 打不开、定位不了、写不进。
    pub fn write_upload_chunk(&self, path: &Path, offset: u64, data: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new().write(true).open(path)?;
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(data)
    }

    /// 收齐了：改名进位置，不强制写盘（施工 IO-1）；已经有这份内容、长短对得上的，删掉暂存的，还是那一个 blob（施工 W-5，
    /// `blob.close`，照 [`Blobs::put`] 同一个办法，`hash` 是边写边算好的）。
    ///
    /// # Errors
    ///
    /// 读不了暂存文件的长短、建不了目录、改不了名。
    pub fn finish_upload(&self, path: &Path, hash: &ContentHash) -> io::Result<()> {
        let size = fs::metadata(path)?.len();
        let fan = self.fan(hash);
        let dest = fan.join(hash.hex());
        if whole_at(&dest, size) {
            freshen(&dest)?;
            discard(path);
            return Ok(());
        }
        create_dir(&fan)?;
        settle(path, &dest)
    }

    /// 扔掉一个分块上传的暂存文件：作废了、连接断了（施工 W-5）。删不掉就留着，下次核心起来照
    /// [`Blobs::clear_uploads`] 清。
    pub fn discard_upload(&self, path: &Path) {
        discard(path);
    }

    /// 核心起来时清掉 `tmp/` 里分块上传留下的暂存：`upload-*`，崩了、被杀留下的（施工 W-5，
    /// `web-module.md`「怎么走」第六条第 6 款）。交回删了几个；`tmp/` 还没建过（还没传过东西）
    /// 当没有，交回 0。单个文件删不掉的跳过，接着清别的，不整个停下。
    ///
    /// # Errors
    ///
    /// 读不了 `tmp/`（不是「没有这个目录」的那种）。
    pub fn clear_uploads(&self) -> io::Result<usize> {
        let tmp = self.dir.join(TMP);
        let entries = match fs::read_dir(&tmp) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(error),
        };
        let mut removed = 0;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let left_over = name.to_str().is_some_and(|name| name.starts_with(UPLOAD));
            if left_over && fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }
}
