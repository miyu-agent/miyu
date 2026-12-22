//! 只读存档转成能接着聊的会话（施工 ARC-1，设计 `58-会话导出和导入.md` 第三节第 5 条，2026-12-22 项目主人改定）：改会话目录里的
//! [`MARKER`]，日志一个字节不动。
//!
//! 记下转的那一刻日志末尾的序号（[`Marker::continued_after`]）：旧对话不抽成记忆，抽取从它后面开始。写法照写小文件的惯例：
//! 同目录的临时文件写好、同步，再改名盖上，半路断了留下的还是原来那一份，再转一次就是。

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;

use miyu_kernel::id::Seq;

use super::{MARKER, Marker, marked, segment_names};
use crate::durable::{create_temp, discard, sync_all, sync_dir, temp_name};

/// 把会话目录 `dir` 里的只读存档转成能接着聊的，交回转没转：不是存档的（没有标记、标记读不懂、已经转过了）什么都不写，交回假。
/// 会话要没在跑：日志末尾的序号照磁盘上的认，调的一方先停下它。
///
/// # Errors
///
/// 读不了日志、写不进标记。出错时标记还是原来那一份。
// 单拎成不内联的函数：一个会话一辈子最多转一次，同 `trash.rs` 的 `sweep`（`perf.md`「排函数」）。
#[inline(never)]
pub fn unarchive(dir: &Path) -> io::Result<bool> {
    let Some(marker) = marked(dir).filter(|marker| marker.archive) else {
        return Ok(false);
    };
    let marker = Marker {
        archive: false,
        continued_after: Some(last_seq(dir)?),
        ..marker
    };
    let text = serde_json::to_vec_pretty(&marker).map_err(io::Error::other)?;
    let (temp, file) = create_temp(dir, || temp_name(MARKER))?;
    let stored = store(file, &text, &temp, &dir.join(MARKER));
    if stored.is_err() {
        discard(&temp);
    }
    stored?;
    sync_dir(dir)?;
    Ok(true)
}

/// 写进临时文件、同步、关上（Windows 上开着的文件改不了名），改名盖上。
fn store(mut file: File, text: &[u8], temp: &Path, path: &Path) -> io::Result<()> {
    file.write_all(text)?;
    sync_all(&file, temp)?;
    drop(file);
    fs::rename(temp, path)
}

/// 日志最后一整行的序号：最后一段的段名是它第一条的序号，数它有几整行。末尾没写完的半行不算（载入时会截掉）。
fn last_seq(dir: &Path) -> io::Result<Seq> {
    let missing = || io::Error::new(io::ErrorKind::NotFound, "no event in the log");
    let name = segment_names(dir)?.pop().ok_or_else(missing)?;
    let first: u64 = name
        .trim_end_matches(".jsonl")
        .parse()
        .map_err(io::Error::other)?;
    let mut segment = BufReader::new(File::open(dir.join(name))?);
    let mut lines = 0u64;
    loop {
        let read = segment.fill_buf()?;
        if read.is_empty() {
            break;
        }
        lines += read
            .iter()
            .map(|byte| u64::from(*byte == b'\n'))
            .sum::<u64>();
        let taken = read.len();
        segment.consume(taken);
    }
    // 刚开的空段（换了段还没写）：最后一条是段名前面那一条。
    Seq::new((first + lines).saturating_sub(1)).ok_or_else(missing)
}
