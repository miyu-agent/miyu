//! 回收处（施工 3-8 三补，`internal/blueprint/store.md` 第 12 条）：删掉的会话，整个会话目录挪进
//! `trash/sessions/<会话编号>/`，里面多一个 `deleted_at`，写着删的时刻；核心起来时清一次，满了留的时限的
//! 真删（2026-09-30 项目主人定：删了的进回收处，留 7 天）。
//!
//! 真删之前先留底（施工 8-15，`07-存储.md` 第六节）：照它的日志算好用量的合计，往日志 `journal.jsonl` 追加一条
//! `usage.purged`（[`crate::usage::purged`]），写进去了才删目录；写不进去的留着，下次再清。
//!
//! 挪是一次改名：要么挪了、要么没挪，不会留半个会话。`deleted_at` 先写进还在原处的会话目录、落了盘，再改名：回收处里
//! 的每一个都带着它；写了没挪成的（回收处建不了、改名出错）当场删掉它（施工 TRI-1）；崩在中间留下的，会话照旧在原处，
//! 日志只认 12 位数字的段，不碍着它。blob 不动：回收随存储的回收那一步（`07-存储.md` 第五节）。
//!
//! 导回删了的会话（施工 TRI-1）：原始包导进来以后，回收处里同编号的旧条目是活动会话日志开头的，附件挪回活动会话、旧条目
//! 删掉（[`forget_superseded`]），不让一个会话两处并存。
//!
//! 看、恢复、手动清（施工 TRI-2）：[`Contents`] 只读每个会话的第一条认父子，分好组；[`restore`] 把一组挪回原处，[`remove_group`]
//! 不等时限真删一组。动里面的会话目录都先拿同一把锁（`hold`）：不然核心起来时的过期清理删到一半，这一个被恢复走，会话就坏了。

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use miyu_kernel::id::{EventKind, SessionId};
use miyu_kernel::origin::By;
use miyu_kernel::raw::RawJson;
use miyu_kernel::time::Timestamp;

use crate::bundle::segment_names;
use crate::durable::{create_dir, is_temp_name, sync_all, sync_dir};
use crate::journal::{self, Entry};
use crate::root::DataRoot;
use crate::usage;

mod by_hand;
mod groups;
pub mod personas;

pub use by_hand::{RestoreError, Stuck, remove_group, restore};
pub use groups::{Contents, Trashed, bytes};

/// 删了的在回收处留几天：7 天（2026-09-30 项目主人定）。以后放进配置。`trash.list` 的 `keep_days` 也照它（施工 TRI-2）。
pub const KEEP_DAYS: u64 = 7;

/// 删了的在回收处留多久（[`KEEP_DAYS`]）：核心起来时照它清，会话、人格共用。
pub const KEEP: Duration = Duration::from_secs(KEEP_DAYS * 24 * 3600);

/// 回收处里每个会话目录下写着删的时刻的那个文件：一行，事件的时刻写法，例如 `2026-09-30T12:00:00.000Z`，加换行。
pub const DELETED_AT: &str = "deleted_at";

/// 挪进、挪出、删掉回收处里的会话目录之前先拿的锁（施工 TRI-2）：一个进程一把。
static CHANGING: Mutex<()> = Mutex::new(());

/// 拿 [`CHANGING`]：挪进来的、过期清理的一个会话拿一次，恢复、手动清的一组拿一次，不整趟占着。等锁的时候别人可能已经动过那个
/// 目录，拿到以后要重新看一遍。别的线程拿着锁崩了，锁护着的是磁盘上的目录、没有内存里的状态，照常用。
fn hold() -> MutexGuard<'static, ()> {
    CHANGING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 把会话 `session` 挪进回收处，删的时刻是 `at`：先在会话目录里写下 `deleted_at`、同步，再把整个目录
/// 改名成回收处里的那一个，同步两头的上一层。回收处没有的先建（Unix 上 0700）。调的一方先停下这个会话：开着的文件
/// Windows 上挪不走。写不完、建不了回收处、改不了名的，删掉刚写的 `deleted_at` 再报错（施工 TRI-1）。
///
/// # Errors
///
/// 会话目录不在；写不了 `deleted_at`；建不了回收处；改不了名（回收处里已经有同名的也算）；同步不了。
pub fn discard(root: &DataRoot, session: &SessionId, at: Timestamp) -> io::Result<()> {
    let _held = hold();
    let from = root.session_dir(session);
    let trash = root.trashed_sessions();
    let stamped = from.join(DELETED_AT);
    let moved = stamp(&stamped, at)
        .and_then(|()| create_dir(&trash))
        .and_then(|()| fs::rename(&from, trash.join(session.as_str())));
    if let Err(error) = moved {
        // 没挪成的收回刚写的 `deleted_at`（施工 TRI-1）：会话照旧在原处，不带着一个说它删了的文件。会话目录不在的本来就没写成，
        // 删不掉的不另报，原来的错要紧。
        drop(fs::remove_file(&stamped));
        return Err(error);
    }
    // 它存的太长的输出是暂存，不跟进回收处，当场删掉（施工 SO-1）。
    crate::outputs::forget(root, session);
    if let Some(sessions) = from.parent() {
        sync_dir(sessions)?;
    }
    sync_dir(&trash)
}

/// 往还在原处的会话目录里写 `deleted_at`：删的时刻 `at` 加换行，同步。
fn stamp(stamped: &Path, at: Timestamp) -> io::Result<()> {
    let mut stamp = File::create(stamped)?;
    stamp.write_all(format!("{at}\n").as_bytes())?;
    sync_all(&stamp, stamped)
}

/// 导入以后回收处里同编号的旧条目怎么处理了（[`forget_superseded`]，施工 TRI-1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Superseded {
    /// 回收处里没有这个会话。
    Absent,
    /// 有，但它的日志不是活动会话日志的开头（可能有活动会话没有的内容），或者活动会话不在：留着不动。
    Kept,
    /// 有，日志是活动会话日志的开头：附件挪回了活动会话，旧条目删了。
    Cleared,
}

/// 会话 `session` 在原处（导进来的、早就在的）、回收处里又有同编号的旧条目时，收掉旧条目（施工 TRI-1）：两处并存的话用量会算两遍，
/// 再删时改名撞上同名的目录。只有旧条目的日志是活动会话日志的开头（`log_starts`，一样的也算）才收：先把它的 `attachments/`
/// 挪回活动会话的 `attachments/`（日志可能引用它们；同名的已经在、内容一样的不挪，内容不一样的整个不收），再删掉旧条目。
/// 别的情形不动。
///
/// # Errors
///
/// 读不了；附件挪不动（同名的内容不一样也算）；删不掉。出错时旧条目留着（附件可能已经挪回了一部分，不丢）。
pub fn forget_superseded(root: &DataRoot, session: &SessionId) -> io::Result<Superseded> {
    let _held = hold();
    let old = root.trashed_sessions().join(session.as_str());
    match fs::symlink_metadata(&old) {
        Ok(_) => clear_superseded(&old, &root.session_dir(session)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Superseded::Absent),
        Err(error) => Err(error),
    }
}

/// [`forget_superseded`] 的后一半：回收处里真有同编号的旧条目时才走到。
// 单拎成不内联的函数：导入时回收处里几乎从来没有同编号的，平常只走到上面那一次查看；并在一起的话这一块算执行过、留在核心的
// 内存里（`perf.md`「排函数」，同 [`sweep`]）。
#[inline(never)]
fn clear_superseded(old: &Path, live: &Path) -> io::Result<Superseded> {
    if !live.is_dir() || !log_starts(old, live)? {
        return Ok(Superseded::Kept);
    }
    restore_attachments(&old.join("attachments"), &live.join("attachments"))?;
    fs::remove_dir_all(old)?;
    if let Some(trash) = old.parent() {
        sync_dir(trash)?;
    }
    Ok(Superseded::Cleared)
}

/// 把回收处旧条目的附件目录 `from` 里的文件挪进活动会话的附件目录 `to`，不覆盖：同名的已经在、内容一样的不挪（随旧条目删），
/// 不一样的报错。崩溃留下的临时文件不挪。`from` 不在的什么都不做。
fn restore_attachments(from: &Path, to: &Path) -> io::Result<()> {
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let mut moved = false;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().is_some_and(is_temp_name) {
            continue;
        }
        let source = entry.path();
        if !entry.file_type()?.is_file() {
            return Err(io::Error::other(format!(
                "{} is not a file, not moving it",
                source.display()
            )));
        }
        let target = to.join(&name);
        match fs::symlink_metadata(&target) {
            Ok(_) if same_bytes(&source, &target)? => continue,
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("{} already exists with other bytes", target.display()),
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        if !moved {
            create_dir(to)?;
            moved = true;
        }
        // 先看过不在再改名：这时活动会话刚导进来、或者早就在，同一个名字同时被存进来的空当可以不管。
        fs::rename(&source, &target)?;
    }
    if moved {
        sync_dir(to)?;
    }
    Ok(())
}

/// 两个文件的字节一样不一样：先比长度。
fn same_bytes(one: &Path, other: &Path) -> io::Result<bool> {
    if fs::metadata(one)?.len() != fs::metadata(other)?.len() {
        return Ok(false);
    }
    Ok(fs::read(one)? == fs::read(other)?)
}

/// 目录 `head` 里的日志是不是目录 `whole` 里日志的开头（施工 TRI-1）：段名一段段对得上，前几段一个字节不差，`head` 的最后一段是
/// `whole` 那一段的开头；一样的也算。`head` 一段都没有的算。
///
/// # Errors
///
/// 两个目录、哪一段读不了。
pub(crate) fn log_starts(head: &Path, whole: &Path) -> io::Result<bool> {
    let (ours, theirs) = (segment_names(head)?, segment_names(whole)?);
    if ours.len() > theirs.len() || ours.iter().zip(&theirs).any(|(one, other)| one != other) {
        return Ok(false);
    }
    for (n, name) in ours.iter().enumerate() {
        let (one, other) = (fs::read(head.join(name))?, fs::read(whole.join(name))?);
        let same = if n + 1 == ours.len() {
            other.starts_with(&one)
        } else {
            one == other
        };
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 清了一次回收处。
#[derive(Debug, Default)]
pub struct Purged {
    /// 真删掉了几个。
    pub removed: usize,
    /// 留下了、却不是因为没满时限的：读不出删的时刻的，删不掉的。哪一个会话，为什么（系统的原话，英文）。
    pub failed: Vec<(SessionId, String)>,
}

/// 清一次回收处：删的时刻离 `now` 满了 `keep` 的，先往日志 `journal.jsonl` 里留一条用量的底（`usage.purged`，时刻是
/// `now`），再连目录整个删掉；留不了底的（会话日志读不了、`journal.jsonl` 写不进）留着，记进 [`Purged::failed`]。没满的、删的时刻比 `now` 还晚的
/// （时钟往回拨过）留着；读不出删的时刻的也留着，记进 [`Purged::failed`]：说不清它删了多久，不猜。名字不合会话编号写法的
/// 不是这里放的，不看。回收处还没有的，什么都不做。看每一个之前拿一次锁（施工 TRI-2）：等锁的时候恢复走了、手动清掉了的跳过。
///
/// # Errors
///
/// 回收处读不了。
pub fn purge(root: &DataRoot, now: Timestamp, keep: Duration) -> io::Result<Purged> {
    let purged = Purged::default();
    let entries = match fs::read_dir(root.trashed_sessions()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(purged),
        Err(error) => return Err(error),
    };
    sweep(root, entries, (now, keep), purged)
}

/// [`purge`] 的后一半：回收处在的时候一条条看、删。
// 单拎成不内联的函数（施工 LW-8）：回收处常常不在，核心起来时只走到上面那几行；并在一起的话这一大块算执行过、留在核心的
// 内存里（`perf.md`「排函数」）。
#[inline(never)]
fn sweep(
    root: &DataRoot,
    entries: fs::ReadDir,
    (now, keep): (Timestamp, Duration),
    mut purged: Purged,
) -> io::Result<Purged> {
    let keep = i64::try_from(keep.as_millis()).unwrap_or(i64::MAX);
    for entry in entries {
        let entry = entry?;
        let Some(session) = entry
            .file_name()
            .to_str()
            .and_then(|name| SessionId::parse(name).ok())
        else {
            continue;
        };
        let dir = entry.path();
        let _held = hold();
        // 列目录以后、拿到锁以前恢复走了、手动清掉了的，不算没清成。
        if fs::symlink_metadata(&dir).is_err_and(|error| error.kind() == io::ErrorKind::NotFound) {
            continue;
        }
        let deleted = match deleted_at(&dir) {
            Ok(deleted) => deleted,
            Err(why) => {
                purged.failed.push((session, why));
                continue;
            }
        };
        if now.unix_millis().saturating_sub(deleted.unix_millis()) < keep {
            continue;
        }
        match remove(root, &session, &dir, now) {
            Ok(()) => purged.removed += 1,
            Err(why) => purged.failed.push((session, why)),
        }
    }
    Ok(purged)
}

/// 真删回收处里的会话 `session`（目录在 `dir`），锁在调的一方手里：先留用量的底，留不了的不删，再连目录删掉。没删成的交回为
/// 什么。
fn remove(root: &DataRoot, session: &SessionId, dir: &Path, now: Timestamp) -> Result<(), String> {
    keep_usage(root, session, dir, now)?;
    fs::remove_dir_all(dir).map_err(|error| error.to_string())
}

/// 真删会话 `session`（目录在 `dir`）之前，照它的日志算好用量的合计，追加进 `journal.jsonl`。一次请求都没有的不写。
fn keep_usage(
    root: &DataRoot,
    session: &SessionId,
    dir: &Path,
    now: Timestamp,
) -> Result<(), String> {
    let Some(summary) = usage::purged::of_log(dir, session).map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    let body = serde_json::to_string(&summary)
        .and_then(|text| serde_json::from_str::<RawJson>(&text))
        .map_err(|error| error.to_string())?;
    let entry = Entry {
        at: now,
        by: By::Kernel,
        cause: None,
        kind: EventKind::parse(usage::PURGED).map_err(|error| error.to_string())?,
        body,
    };
    journal::append_unsynced(&root.journal_file(), entry)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// 回收处里的目录 `dir`（会话的、人格的）写着的删的时刻。读不了、写法不对的，交回为什么。
fn deleted_at(dir: &Path) -> Result<Timestamp, String> {
    let text = fs::read_to_string(dir.join(DELETED_AT)).map_err(|error| error.to_string())?;
    Timestamp::parse(text.trim_end()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
