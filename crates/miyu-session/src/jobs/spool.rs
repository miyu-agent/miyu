//! 一条后台命令的输出怎么落盘（施工 AUD-8，`internal/blueprint/store.md` 的 `jobs/`，审计 M-3）：开头 [`Kept::head`] 个
//! 字节写进 `jobs/<编号>.out`；过了开头的写进末尾的一段段 `jobs/<编号>.out.<从第几个字起>`，一段写满 [`Kept::part`] 个
//! 字节开下一段，只留最新的两段，更早的删掉。一条命令在盘上最多占开头加两段（出厂 16 + 2 × 8 = 32 MiB），不管它输出
//! 多少；原来整份写盘、5 GB 才停，结束时再抄一份。
//!
//! 读（[`open`]）照盘上的样子拼：开头、丢了中间的那一行省略（和子代理回报截在中间的同一行，`core/jobs/subagent-omitted.txt`，
//! [`Reports::seam`]）、留着的几段。跑着的、载入时补 `aborted` 的都照它读；结束时（[`Spool::finish`]）照同样的拼法把省略
//! 那一行和几段接到开头那一份后面、删掉几段，这一份整个挪进 blob（`output.rs`），读到的和跑着时读到的拼法一样。
//!
//! 人用 `!` 打的命令跑着时也照这个写法写（施工 BG-1，`shell/<序号>.out`）：写的一头、读的拼法只认开头那一份在哪
//! （[`Spool::new`]、[`open`]），末尾的段放在它旁边（`miyu_store::jobs::part_of`）。
//!
//! 数值（2026-12-04 AUD-8）：Codex 的 unified exec 在内存里留头尾各一半、共 1 MiB；Claude Code 后台命令整份写盘，5 GB 停掉；
//! LiteMiyu 一条 100 MiB。这里留在盘上、头尾都给她读，几十 MiB 够看清开头怎么起的、最后怎么了，又不至于一条忘了停的
//! `yes` 写满磁盘。

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use miyu_kernel::session::Reports;
use miyu_store::jobs::{part_of, parts_of};
use miyu_tool::Text;

use crate::TARGET;

/// 留多少：开头多少字节、末尾一段多少字节（留最新的两段）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Kept {
    /// 开头留多少字节。
    pub(crate) head: u64,
    /// 末尾一段写满多少字节开下一段。
    pub(crate) part: u64,
}

/// 出厂的：开头 16 MiB，末尾一段 8 MiB（末尾留 8 到 16 MiB）。
pub(crate) const KEPT: Kept = Kept {
    head: 16 << 20,
    part: 8 << 20,
};

/// 写的一头：读输出的线程一段段交来，照 [`Kept`] 写进开头或者末尾的一段。
pub(super) struct Spool {
    /// 开头那一份在哪：末尾的段放在它旁边。
    path: PathBuf,
    kept: Kept,
    /// 开头那一份，写的一头。
    head: File,
    /// 开头写了多少字节。
    head_len: u64,
    /// 开头写满了：之后的都进末尾的段。
    head_full: bool,
    /// 一共交来了多少个字，丢掉的也算：下一段照它起名。
    chars: u64,
    /// 正在写的那一段。
    part: Option<Part>,
    /// 上一段从第几个字起：再开一段时删掉它。
    older: Option<u64>,
}

/// 正在写的末尾一段。
struct Part {
    from: u64,
    file: File,
    len: u64,
}

impl Spool {
    /// 开头那一份在 `path`，已经建好、开着写的是 `head`。
    pub(super) fn new(path: PathBuf, head: File, kept: Kept) -> Spool {
        Spool {
            path,
            kept,
            head,
            head_len: 0,
            head_full: false,
            chars: 0,
            part: None,
            older: None,
        }
    }

    /// 写一段：开头还有地方的先写开头，切在一个字后面；剩下的写进末尾的段。
    ///
    /// # Errors
    ///
    /// 写不进去（磁盘满了之类）、建不了下一段。
    pub(super) fn write(&mut self, text: &str) -> io::Result<()> {
        let mut rest = text;
        if !self.head_full {
            let room = usize::try_from(self.kept.head - self.head_len).unwrap_or(usize::MAX);
            let mut cut = room.min(rest.len());
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            let (now, later) = rest.split_at(cut);
            self.head.write_all(now.as_bytes())?;
            self.head_len += now.len() as u64;
            self.chars += count(now.as_bytes());
            self.head_full = !later.is_empty() || self.head_len >= self.kept.head;
            rest = later;
        }
        if rest.is_empty() {
            return Ok(());
        }
        let size = rest.len() as u64;
        let part = match self.part.take() {
            Some(part) if part.len == 0 || part.len + size <= self.kept.part => part,
            done => self.next(done)?,
        };
        let part = self.part.insert(part);
        part.file.write_all(rest.as_bytes())?;
        part.len += size;
        self.chars += count(rest.as_bytes());
        Ok(())
    }

    /// 开下一段，从这时一共的字数起名；`done` 是写满了的那一段，成了上一段，原来的上一段删掉。
    fn next(&mut self, done: Option<Part>) -> io::Result<Part> {
        let file = File::create(part_of(&self.path, self.chars))?;
        if let Some(older) = self.older.take() {
            let path = part_of(&self.path, older);
            if let Err(error) = std::fs::remove_file(&path) {
                tracing::warn!(target: TARGET, error = %error, "job output part not removed");
            }
        }
        self.older = done.map(|done| done.from);
        Ok(Part {
            from: self.chars,
            file,
            len: 0,
        })
    }

    /// 结束了：照 [`open`] 的拼法把省略那一行和末尾几段接到开头那一份后面，删掉几段。之后开头那一份（`jobs/<编号>.out`）
    /// 就是整份。
    ///
    /// # Errors
    ///
    /// 读不了开头那一份、末尾的段；写不进去。
    pub(super) fn finish(mut self, cut: &Reports) -> io::Result<()> {
        self.part = None;
        let pieces = pieces(&self.path, cut)?;
        for piece in pieces.into_iter().skip(1) {
            io::copy(&mut piece.text.take(piece.len), &mut self.head)?;
            if let Some(path) = piece.path {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// 照盘上的样子拼出来读：开头那一份在 `head`，接着省略的一行、留着的几段。开头那一份开不了的（没有、被删了）没有。
/// 末尾的段开到一半被删掉的（正写着的那一头刚开了下一段）跳过它。
pub(crate) fn open(head: &Path, cut: &Reports) -> Option<Box<dyn Text>> {
    let pieces = pieces(head, cut).ok()?;
    Some(Box::new(Joined { pieces, at: 0 }))
}

/// 拼起来的一块：读的一头、多长；末尾的段带着它在哪（结束时删掉）。
struct Piece {
    text: Box<dyn Text>,
    len: u64,
    path: Option<PathBuf>,
}

/// 拼成的几块，头一块是开头那一份。先都开好、量好长短：之后正写着的那一头再写、再删，读的照开的那一刻。
fn pieces(path: &Path, cut: &Reports) -> io::Result<Vec<Piece>> {
    let mut head = File::open(path)?;
    let head_len = head.metadata()?.len();
    let mut tail: Vec<(u64, Piece)> = Vec::new();
    for (from, path) in parts_of(path) {
        let Ok(file) = File::open(&path) else {
            continue;
        };
        let len = file.metadata()?.len();
        let text = Box::new(file);
        tail.push((
            from,
            Piece {
                text,
                len,
                path: Some(path),
            },
        ));
    }
    let seam = match tail.first() {
        Some((from, _)) => seam(&mut head, head_len, *from, cut)?,
        None => Vec::new(),
    };
    let mut pieces = vec![Piece {
        text: Box::new(head),
        len: head_len,
        path: None,
    }];
    if !seam.is_empty() {
        pieces.push(Piece {
            len: seam.len() as u64,
            text: Box::new(io::Cursor::new(seam)),
            path: None,
        });
    }
    pieces.extend(tail.into_iter().map(|(_, piece)| piece));
    Ok(pieces)
}

/// 开头那一份 `head`（`len` 个字节）和从第 `from` 个字起的末尾之间丢了的：照 [`Reports::seam`] 一行，开头不是以换行结尾的
/// 先换一行（同 [`Reports::join`]）。没丢的、快照里没有这一行的，是空的。数完把 `head` 拨回开头。
fn seam(head: &mut File, len: u64, from: u64, cut: &Reports) -> io::Result<Vec<u8>> {
    let mut chars = 0;
    let mut last = b'\n';
    let mut buffer = vec![0u8; 64 * 1024];
    let mut reader = (&mut *head).take(len);
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        chars += count(&buffer[..read]);
        last = buffer[read - 1];
    }
    head.seek(SeekFrom::Start(0))?;
    let omitted = usize::try_from(from.saturating_sub(chars)).unwrap_or(usize::MAX);
    let line = match omitted {
        0 => String::new(),
        omitted => cut.seam(omitted),
    };
    if line.is_empty() {
        return Ok(Vec::new());
    }
    let mut seam = Vec::with_capacity(line.len() + 1);
    if last != b'\n' {
        seam.push(b'\n');
    }
    seam.extend_from_slice(line.as_bytes());
    Ok(seam)
}

/// 几块接成一份：能从头读，也能跳到中间（头带 `after` 读 `job.output`，施工 V-6 上）。每一块只读开的那一刻的长短。
struct Joined {
    pieces: Vec<Piece>,
    /// 读到第几个字节。
    at: u64,
}

impl Read for Joined {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut start = 0;
        for piece in &mut self.pieces {
            if self.at < start + piece.len {
                let within = self.at - start;
                piece.text.seek(SeekFrom::Start(within))?;
                let room = usize::try_from(piece.len - within)
                    .unwrap_or(usize::MAX)
                    .min(buf.len());
                let read = piece.text.read(&mut buf[..room])?;
                self.at += read as u64;
                return Ok(read);
            }
            start += piece.len;
        }
        Ok(0)
    }
}

impl Seek for Joined {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let total: u64 = self.pieces.iter().map(|piece| piece.len).sum();
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(delta) => total.checked_add_signed(delta),
            SeekFrom::Current(delta) => self.at.checked_add_signed(delta),
        };
        self.at =
            at.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before the start"))?;
        Ok(self.at)
    }
}

/// 有多少个字：写进去的都是解好的 UTF-8，不是接续字节的每个字节算一个字，和前台的数法一样。
pub(super) fn count(bytes: &[u8]) -> u64 {
    bytes.iter().filter(|&&byte| byte & 0xC0 != 0x80).count() as u64
}

#[cfg(test)]
mod tests;
