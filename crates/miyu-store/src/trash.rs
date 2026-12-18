//! 回收处（施工 3-8 三补，`internal/blueprint/store.md` 第 12 条）：删掉的会话，整个会话目录挪进
//! `trash/sessions/<会话编号>/`，里面多一个 `deleted_at`，写着删的时刻；核心起来时清一次，满了留的时限的
//! 真删（2026-09-30 项目主人定：删了的进回收处，留 7 天）。
//!
//! 真删之前先留底（施工 8-15，`07-存储.md` 第六节）：照它的日志算好用量的合计，往日志 `journal.jsonl` 追加一条
//! `usage.purged`（[`crate::usage::purged`]），写进去了才删目录；写不进去的留着，下次再清。
//!
//! 挪是一次改名：要么挪了、要么没挪，不会留半个会话。`deleted_at` 先写进还在原处的会话目录、落了盘，再改名：回收处里
//! 的每一个都带着它；写了没来得及挪的，会话照旧在原处，日志只认 12 位数字的段，不碍着它。blob 不动：回收随存储的回收
//! 那一步（`07-存储.md` 第五节）。

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use miyu_kernel::id::{EventKind, SessionId};
use miyu_kernel::origin::By;
use miyu_kernel::raw::RawJson;
use miyu_kernel::time::Timestamp;

use crate::durable::{create_dir, sync_all, sync_dir};

pub mod personas;
use crate::journal::{self, Entry};
use crate::root::DataRoot;
use crate::usage;

/// 回收处里每个会话目录下写着删的时刻的那个文件：一行，事件的时刻写法，例如 `2026-09-30T12:00:00.000Z`，加换行。
pub const DELETED_AT: &str = "deleted_at";

/// 把会话 `session` 挪进回收处，删的时刻是 `at`：先在会话目录里写下 `deleted_at`、同步，再把整个目录
/// 改名成回收处里的那一个，同步两头的上一层。回收处没有的先建（Unix 上 0700）。调的一方先停下这个会话：开着的文件
/// Windows 上挪不走。建回收处或改名失败时，删掉刚写的 `deleted_at` 并同步原目录，不在原会话里留脏标记。
///
/// # Errors
///
/// 会话目录不在；写不了 `deleted_at`；建不了回收处；改不了名（回收处里已经有同名的也算）；同步不了。
pub fn discard(root: &DataRoot, session: &SessionId, at: Timestamp) -> io::Result<()> {
    let from = root.session_dir(session);
    let trash = root.trashed_sessions();
    let stamped = from.join(DELETED_AT);
    let mut stamp = File::create(&stamped)?;
    stamp.write_all(format!("{at}\n").as_bytes())?;
    sync_all(&stamp, &stamped)?;
    drop(stamp);
    let moved = create_dir(&trash).and_then(|()| fs::rename(&from, trash.join(session.as_str())));
    if let Err(error) = moved {
        drop(fs::remove_file(&stamped));
        drop(sync_dir(&from));
        return Err(error);
    }
    if let Some(sessions) = from.parent() {
        sync_dir(sessions)?;
    }
    sync_dir(&trash)
}

/// 如果回收处里存在会话 `session` 的同编号条目，将它连目录整个删掉（如重新导入已覆盖旧内容的同编号会话后）。
/// 存在并删掉了交回 `true`，本来就不在的交回 `false`。
///
/// # Errors
///
/// 删不掉或同步不了回收处目录。
// 单拎成不内联的函数：核心启动路径不走这里（`perf.md`「排函数」）。
#[inline(never)]
pub fn remove(root: &DataRoot, session: &SessionId) -> io::Result<bool> {
    let trash = root.trashed_sessions();
    let dir = trash.join(session.as_str());
    match fs::remove_dir_all(&dir) {
        Ok(()) => {
            sync_dir(&trash)?;
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// 清理回收处旧条目之前，把它的 `attachments/` 挪回活动会话目录 `sessions/<session>/attachments/`。
/// 若目标目录里已有同名文件则不覆盖；回收处条目没有 `attachments/` 目录时什么都不做、交回 `false`。
///
/// # Errors
///
/// 读源目录、挪动文件或同步目录失败；或目标 `attachments` 存在但不是目录。
// 单拎成不内联的函数：核心启动路径不走这里（`perf.md`「排函数」）。
#[inline(never)]
pub fn rescue_attachments(root: &DataRoot, session: &SessionId) -> io::Result<bool> {
    let trash_dir = root.trashed_sessions().join(session.as_str());
    let from = trash_dir.join("attachments");
    match from.symlink_metadata() {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    }
    let session_dir = root.session_dir(session);
    let to = crate::attachments::dir(root, session);
    match to.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::rename(&from, &to)?;
            sync_dir(&session_dir)?;
            sync_dir(&trash_dir)?;
            return Ok(true);
        }
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "attachments destination is not a directory",
            ));
        }
        Err(error) => return Err(error),
    }
    let mut moved = false;
    let mut failed: Option<io::Error> = None;
    for entry in fs::read_dir(&from)? {
        let entry = entry?;
        let dst = to.join(entry.file_name());
        if dst.symlink_metadata().is_ok() {
            continue;
        }
        match fs::rename(entry.path(), &dst) {
            Ok(()) => moved = true,
            Err(error) if failed.is_none() => failed = Some(error),
            Err(_) => {}
        }
    }
    if moved {
        sync_dir(&to)?;
        sync_dir(&from)?;
    }
    if let Some(error) = failed {
        return Err(error);
    }
    Ok(moved)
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
/// 不是这里放的，不看。回收处还没有的，什么都不做。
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
        if let Err(why) = keep_usage(root, &session, &dir, now) {
            purged.failed.push((session, why));
            continue;
        }
        match fs::remove_dir_all(&dir) {
            Ok(()) => purged.removed += 1,
            Err(error) => purged.failed.push((session, error.to_string())),
        }
    }
    Ok(purged)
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
