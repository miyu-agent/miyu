//! 工具交回的字太长、给她看的只留一部分时，完整的那一份存在哪（施工 SO-1，`internal/blueprint/store.md`「太长的输出」）：
//! `var/tmp/output-<会话>-<哪一次>.txt`，一次一个文件，Unix 上 0600（目录照数据根的规矩 0700）。
//!
//! 为什么在这里：核心写、沙盒里的命令读。读，三种级别都行：只读什么都不藏，关起来的会话读得到数据根里凭据以外的，文件工具
//! 照样；系统的临时目录关起来的会话读不到，写进工作目录又弄脏人的项目。`var/tmp/` 本来就是放一阵就清的
//! （[`DataRoot::sweep_var_tmp`]，7 天没碰的），文件直接放在它下面，一个一项，照那一条清。
//!
//! 有上限：一份最多 [`LIMIT`] 字节，多的不写；加起来最多 [`TOTAL`] 字节，建新的之前从最旧的删起，顺手删放过了时限的（核心
//! 一直开着的也清得掉）。会话删了，它的跟着删（[`forget`]）。写到一半不要了的（写不进、命令被叫停）删掉，不留半份。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use miyu_kernel::id::SessionId;

use crate::durable;
use crate::root::{DataRoot, STALE_VAR_TMP};

/// 一份最多存多少字节：64 MiB。
pub const LIMIT: u64 = 64 << 20;

/// 几份加起来最多多少字节：1 GiB。
pub const TOTAL: u64 = 1 << 30;

/// 文件名的开头：`var/tmp/` 里还有别人的，只认自己的。
const PREFIX: &str = "output-";

/// 文件名的结尾。
const SUFFIX: &str = ".txt";

/// 同一次里存了好几份的（脚本里又调了几次工具），名字后面接的数最多试到几。
const TRIES: u32 = 10_000;

/// 会话 `session` 的 `name` 这一次（调用编号之类，做得了文件名的）的输出放在哪：交给 [`Output::create`]、[`save`]，真建时
/// 才加上结尾，已经有的换一个名字。
pub fn place(root: &DataRoot, session: &SessionId, name: &str) -> PathBuf {
    root.var_tmp().join(format!("{PREFIX}{session}-{name}"))
}

/// 存好的一份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// 在哪：真实位置，照能交给别的程序用的写法。
    pub path: PathBuf,
    /// 存了多少个字。
    pub chars: u64,
    /// 是不是全的：过了 [`LIMIT`] 的只有开头那一段。
    pub whole: bool,
}

/// 正在写的一份：没有 [`Output::finish`] 就丢掉的，文件跟着删。
#[derive(Debug)]
pub struct Output {
    /// 写完了、交出去了的是空的。
    file: Option<File>,
    path: PathBuf,
    limit: u64,
    bytes: u64,
    chars: u64,
    whole: bool,
}

impl Output {
    /// 在 `place`（[`place`] 给的）建一份空的，先照 [`TOTAL`] 腾地方。
    ///
    /// # Errors
    ///
    /// 建不了 `var/tmp/`、建不了文件；数据根不在了。
    pub fn create(place: &Path) -> io::Result<Output> {
        Output::create_within(place, LIMIT, TOTAL)
    }

    /// 同 [`Output::create`]，一份最多 `limit` 字节、一共最多 `total`：测试里换小的。
    fn create_within(place: &Path, limit: u64, total: u64) -> io::Result<Output> {
        let dir = place.parent().unwrap_or(Path::new(""));
        durable::create_dir(dir)?;
        // `var/`、`var/tmp/` 换成了链接的不存：腾地方时会顺着它删外面的文件。
        for level in [Some(dir), dir.parent()].into_iter().flatten() {
            if !fs::symlink_metadata(level)?.is_dir() {
                return Err(io::Error::other(format!("{} is a link", level.display())));
            }
        }
        make_room(dir, total.saturating_sub(limit), SystemTime::now());
        for n in 1..=TRIES {
            let mut name = place.file_name().unwrap_or_default().to_os_string();
            if n > 1 {
                name.push(format!("-{n}"));
            }
            name.push(SUFFIX);
            let path = dir.join(name);
            match private().open(&path) {
                Ok(file) => {
                    return Ok(Output {
                        file: Some(file),
                        path,
                        limit,
                        bytes: 0,
                        chars: 0,
                        whole: true,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    /// 接着写一段：过了上限的切在一个字后面，之后的都不写。
    ///
    /// # Errors
    ///
    /// 写不进去（磁盘满了之类）：这一份不能再用，丢掉它。
    pub fn write(&mut self, text: &str) -> io::Result<()> {
        let Some(file) = self.file.as_mut().filter(|_| self.whole) else {
            return Ok(());
        };
        let room = usize::try_from(self.limit - self.bytes).unwrap_or(usize::MAX);
        let part = &text[..text.floor_char_boundary(room)];
        file.write_all(part.as_bytes())?;
        self.bytes += part.len() as u64;
        self.chars += part.chars().count() as u64;
        self.whole = part.len() == text.len();
        Ok(())
    }

    /// 过了上限、之后都不写了：调的一方不用再备字。
    #[must_use]
    pub fn full(&self) -> bool {
        !self.whole
    }

    /// 写完了：交回在哪、存了多少。写着的时候被别处删了的（腾地方、人清掉）没有。
    #[must_use]
    pub fn finish(mut self) -> Option<Saved> {
        self.file = None;
        let real = fs::canonicalize(&self.path).ok()?;
        Some(Saved {
            path: miyu_fs::usable(&real),
            chars: self.chars,
            whole: self.whole,
        })
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // 先放下句柄再删：Windows 上开着的删不掉。
        if self.file.take().is_some() {
            drop(fs::remove_file(&self.path));
        }
    }
}

/// 把整份 `text` 存在 `place`（[`place`] 给的）。放不下的（过了 [`LIMIT`]）不留，报错。
///
/// # Errors
///
/// 建不了、写不进；太长。
pub fn save(place: &Path, text: &str) -> io::Result<Saved> {
    if text.len() as u64 > LIMIT {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let mut output = Output::create(place)?;
    output.write(text)?;
    output
        .finish()
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

/// 会话 `session` 删了：它存的都删掉。删不掉的留给时限，不挡删会话。
pub fn forget(root: &DataRoot, session: &SessionId) {
    let own = format!("{PREFIX}{session}-");
    for (path, _) in stored(&root.var_tmp(), &own) {
        drop(fs::remove_file(path));
    }
}

/// 腾地方：`dir` 里放过了时限的删掉，剩下的加起来还多过 `most` 字节的从最旧的删起。删不掉的跳过。
fn make_room(dir: &Path, most: u64, now: SystemTime) {
    let mut kept: Vec<(SystemTime, u64, PathBuf)> = stored(dir, PREFIX)
        .filter_map(|(path, meta)| Some((meta.modified().ok()?, meta.len(), path)))
        .collect();
    kept.sort_unstable();
    let mut total: u64 = kept.iter().map(|(_, size, _)| size).sum();
    for (at, size, path) in kept {
        let stale = now.duration_since(at).is_ok_and(|age| age >= STALE_VAR_TMP);
        if !stale && total <= most {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

/// `dir` 里名字以 `prefix` 开头的普通文件（不跟链接）；目录不在、读不了的当没有。
fn stored(dir: &Path, prefix: &str) -> impl Iterator<Item = (PathBuf, fs::Metadata)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(move |entry| {
            let name = entry.file_name();
            name.to_str()
                .is_some_and(|name| name.starts_with(prefix) && name.ends_with(SUFFIX))
        })
        .filter_map(|entry| {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).ok()?;
            meta.is_file().then_some((path, meta))
        })
}

/// 只许新建地写，Unix 上只有本人能读能写。
fn private() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

#[cfg(test)]
mod tests;
