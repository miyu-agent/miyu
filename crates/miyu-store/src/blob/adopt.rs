//! 把写好的一份文件整个挪进 blob（施工 AUD-8）：后台命令的输出结束时只有盘上那一份，算出哈希、改名进位置，不另抄第二份
//! （审计 M-3：原来抄一份，`jobs/<编号>.out` 留着，一条命令占两份）。

use std::io;
use std::path::Path;

use miyu_kernel::id::ContentHash;

use super::{Blobs, copy, freshen, settle, whole_at};
use crate::durable::{create_dir, discard};

impl Blobs {
    /// 把文件 `source` 挪成 blob，交回它的哈希：边读边算哈希，读到的每一段也交给 `each`（数字数之类）；再改名进位置，修改
    /// 时间刷成现在（回收的宽限期按修改时间算，命令最后一次写输出可能是很久以前）。已经有这份内容、长短对得上的，删掉
    /// `source`，还是那一个 blob。改不了名的（不在同一个文件系统上）照 [`Blobs::put_file`] 抄一份，再删掉 `source`。成了以后
    /// `source` 不在了。不强制写盘（施工 IO-1）。
    ///
    /// # Errors
    ///
    /// 读不了 `source`；建不了目录；改不了名、也抄不进去。
    pub fn adopt(&self, source: &Path, each: impl FnMut(&[u8])) -> io::Result<ContentHash> {
        let (hash, size) = copy(source, &mut io::sink(), each)?;
        let fan = self.fan(&hash);
        let path = fan.join(hash.hex());
        if whole_at(&path, size) {
            freshen(&path)?;
            discard(source);
            return Ok(hash);
        }
        create_dir(&fan)?;
        if settle(source, &path).is_err() {
            self.put_file(source, |_| {})?;
            discard(source);
        }
        freshen(&path)?;
        Ok(hash)
    }
}

#[cfg(test)]
mod tests;
