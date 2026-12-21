//! 人手动的两样（施工 TRI-2，`internal/blueprint/store.md` 第 12 条第 5、6 款）：恢复一组、真删一组。组是 [`Contents`] 认好的
//! （它自己在最前、一层层往下），这里从最深的办起、它自己最后：半路崩了、出错了，它还在回收处里、列得出来，再办一次接着
//! 办完。整组拿着 [`hold`] 那把锁，和核心起来时的过期清理错开；拿到锁以后重新看一遍哪几个还在。
//!
//! [`Contents`]: super::Contents

use std::fs;
use std::io;
use std::path::Path;

use miyu_kernel::id::SessionId;
use miyu_kernel::time::Timestamp;

use super::{DELETED_AT, hold, remove};
use crate::durable::{create_dir, sync_dir};
use crate::root::DataRoot;

/// 恢复不了（[`restore`]）。
#[derive(Debug)]
pub enum RestoreError {
    /// 回收处里没有这个会话：本来就没有，或者等锁的时候清掉了。
    Missing,
    /// `sessions/` 里已经有同编号的，哪一个：整组什么都没动。
    Exists(SessionId),
    /// 挪到一半出错。
    Io {
        /// 停在哪一个会话。
        session: SessionId,
        /// 为什么。
        error: io::Error,
        /// 出错以前已经挪回去的，最深的在前。
        moved: Vec<SessionId>,
    },
}

/// 把 `group` 这一组挪回 `sessions/`，`group` 的第一个是要恢复的那个会话，后面是它的子孙。先看一遍：哪一个在 `sessions/` 里已经有
/// 同编号的，整组不动。挪每一个之前先叫 `ready`（端点照它揭掉检索库里的墓碑）；挪回以后才删 `deleted_at`，删不掉的不另报：会话
/// 日志只认 12 位数字的段，留着不碍事，再删时照新的写。一个会话一次改名，挪一个同步一次两头的上一层；`sessions/` 没有的先建。
/// 交回挪回去的，它自己在最前。
///
/// # Errors
///
/// 见 [`RestoreError`]。
// 单拎成不内联的函数：恢复很少见（`perf.md`「排函数」，同 `trash.rs` 的 `sweep`）。
#[inline(never)]
pub fn restore(
    root: &DataRoot,
    group: &[SessionId],
    mut ready: impl FnMut(&SessionId),
) -> Result<Vec<SessionId>, RestoreError> {
    let _held = hold();
    let trash = root.trashed_sessions();
    let mut moved = Vec::new();
    let stuck = |session: &SessionId, error, moved| RestoreError::Io {
        session: session.clone(),
        error,
        moved,
    };
    let mut there = Vec::new();
    for (n, session) in group.iter().enumerate() {
        match exists(&trash.join(session.as_str())) {
            Ok(true) => there.push(session),
            // 它自己没了的不算恢复；子孙没了的（等锁的时候清掉了）照样恢复别的。
            Ok(false) if n == 0 => return Err(RestoreError::Missing),
            Ok(false) => {}
            Err(error) => return Err(stuck(session, error, moved)),
        }
    }
    if there.is_empty() {
        return Err(RestoreError::Missing);
    }
    for session in &there {
        match exists(&root.session_dir(session)) {
            Ok(false) => {}
            Ok(true) => return Err(RestoreError::Exists((*session).clone())),
            Err(error) => return Err(stuck(session, error, moved)),
        }
    }
    let sessions = root.sessions_dir();
    for session in there.into_iter().rev() {
        ready(session);
        let to = root.session_dir(session);
        let back =
            create_dir(&sessions).and_then(|()| fs::rename(trash.join(session.as_str()), &to));
        if let Err(error) = back {
            return Err(stuck(session, error, moved));
        }
        moved.push(session.clone());
        drop(fs::remove_file(to.join(DELETED_AT)));
        if let Err(error) = sync_dir(&sessions).and_then(|()| sync_dir(&trash)) {
            return Err(stuck(session, error, moved));
        }
    }
    moved.reverse();
    Ok(moved)
}

/// 一组没删完（[`remove_group`]）：停在哪一个、为什么。
#[derive(Debug)]
pub struct Stuck {
    /// 停在哪一个会话。
    pub session: SessionId,
    /// 为什么，英文。
    pub error: String,
    /// 在它以前真删掉了几个。
    pub removed: usize,
    /// 还留在回收处里的几个，连它一起算。
    pub left: usize,
}

/// 真删 `group` 这一组，交回删了几个；这时一个都不在回收处的是 0。规矩同过期清理：每一个先往 `journal.jsonl` 留用量的底
/// （时刻是 `now`），留不了的不删。有一个删不成就停下，比它浅的都留着：组长还在，列得出来，再删一次接着删完。
///
/// # Errors
///
/// 有一个留不了底、删不掉。
#[inline(never)]
pub fn remove_group(root: &DataRoot, group: &[SessionId], now: Timestamp) -> Result<usize, Stuck> {
    let _held = hold();
    let trash = root.trashed_sessions();
    let there: Vec<&SessionId> = group
        .iter()
        // 看不了的当还在：删的时候报出来。
        .filter(|session| exists(&trash.join(session.as_str())).unwrap_or(true))
        .collect();
    for (removed, session) in there.iter().rev().enumerate() {
        remove(root, session, &trash.join(session.as_str()), now).map_err(|error| Stuck {
            session: (*session).clone(),
            error,
            removed,
            left: there.len() - removed,
        })?;
    }
    Ok(there.len())
}

/// `path` 这时在不在，不跟链接。
fn exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}
