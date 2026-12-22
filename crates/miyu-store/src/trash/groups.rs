//! 看一眼回收处里有哪些会话（施工 TRI-2，`internal/blueprint/store.md` 第 12 条第 5 款）：只读每个会话日志的第一条，认父子、
//! 场所、关没关着，不读整份日志。一个会话连同回收处里它的子孙是一组：照 `session.created` 的 `parent` 一层层往下，不看删的
//! 时刻是否相同；父会话不在回收处的是组长。

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io;
use std::path::Path;

use miyu_kernel::event::Body;
use miyu_kernel::id::{SessionId, VenueId};
use miyu_kernel::time::Timestamp;

use super::deleted_at;
use crate::log::first_event;
use crate::root::DataRoot;

/// 回收处里的一个会话，照它日志的第一条认。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trashed {
    /// 会话编号。
    pub session: SessionId,
    /// 父会话：子会话才有，它这时不一定在回收处。
    pub parent: Option<SessionId>,
    /// 场所。
    pub venue: VenueId,
    /// 关没关在沙盒里：人的头碰不碰得到它先照这个判，关着的端点另看它的沙盒开关（施工 TRI-3）。
    pub confined: bool,
    /// 删的时刻；读不出来的是空的。
    pub deleted_at: Option<Timestamp>,
}

/// 某一刻回收处里的会话，父子认好了。之后挪走、删掉的它不知道：动手的几个函数拿到锁以后各自重新看一遍。
#[derive(Debug, Default)]
pub struct Contents {
    /// 认得出来的。
    found: BTreeMap<SessionId, Trashed>,
    /// 父会话 → 它在回收处里的子会话。
    children: BTreeMap<SessionId, Vec<SessionId>>,
    /// 日志第一条读不出来的：哪一个、为什么（系统的原话，英文）。认不出场所和父子，不算进任何一组。
    pub unread: Vec<(SessionId, String)>,
}

impl Contents {
    /// 看一眼回收处。名字不合会话编号写法的不是这里放的，不看；回收处还没有的是空的。
    ///
    /// # Errors
    ///
    /// 回收处读不了。
    // 单拎成不内联的函数：平常没人看回收处（`perf.md`「排函数」，同 `trash.rs` 的 `sweep`）。
    #[inline(never)]
    pub fn read(root: &DataRoot) -> io::Result<Contents> {
        let mut contents = Contents::default();
        let entries = match fs::read_dir(root.trashed_sessions()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(contents),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let Some(session) = entry
                .file_name()
                .to_str()
                .and_then(|name| SessionId::parse(name).ok())
            else {
                continue;
            };
            match recognize(&entry.path(), session.clone()) {
                Ok(trashed) => {
                    if let Some(parent) = &trashed.parent {
                        let below = contents.children.entry(parent.clone()).or_default();
                        below.push(session.clone());
                    }
                    contents.found.insert(session, trashed);
                }
                Err(why) => contents.unread.push((session, why)),
            }
        }
        for below in contents.children.values_mut() {
            below.sort();
        }
        Ok(contents)
    }

    /// 各组的组长，照删的时刻从新到旧，一样的照会话编号从新到旧；读不出删的时刻的排最后。
    pub fn leaders(&self) -> Vec<&Trashed> {
        let mut leaders: Vec<&Trashed> = self
            .found
            .values()
            .filter(|one| self.parent_of(one).is_none())
            .collect();
        leaders.sort_by(|a, b| (b.deleted_at, &b.session).cmp(&(a.deleted_at, &a.session)));
        leaders
    }

    /// 会话 `session` 所在那一组的组长：顺着父会话往上，走到父会话不在回收处的那一个；它自己就是组长的是它自己。回收处里
    /// 认不出这个会话的没有。父子绕成环的（日志坏了才会有）也没有，不死循环。
    pub fn leader_of(&self, session: &SessionId) -> Option<&Trashed> {
        let mut at = self.found.get(session)?;
        for _ in 0..self.found.len() {
            match self.parent_of(at) {
                Some(parent) => at = parent,
                None => return Some(at),
            }
        }
        None
    }

    /// 会话 `session` 和回收处里它的子孙：它自己在最前，一层层往下，所以倒过来是最深的在前。回收处里认不出它的是空的。
    pub fn group(&self, session: &SessionId) -> Vec<SessionId> {
        let mut group = Vec::new();
        let mut next: VecDeque<&SessionId> = self
            .found
            .get(session)
            .map(|one| &one.session)
            .into_iter()
            .collect();
        while let Some(at) = next.pop_front() {
            if group.contains(at) {
                continue;
            }
            group.push(at.clone());
            next.extend(self.children.get(at).into_iter().flatten());
        }
        group
    }

    /// `one` 在回收处里的父会话。
    fn parent_of(&self, one: &Trashed) -> Option<&Trashed> {
        self.found.get(one.parent.as_ref()?)
    }
}

/// 照日志第一条认目录 `dir` 里的会话 `session`；认不出来的交回为什么。
fn recognize(dir: &Path, session: SessionId) -> Result<Trashed, String> {
    let first = first_event(dir).map_err(|error| error.to_string())?;
    let Body::SessionCreated(created) = first.body else {
        return Err("the first event is not session.created".to_string());
    };
    Ok(Trashed {
        session,
        parent: created.parent,
        venue: created.venue,
        confined: created.confined,
        deleted_at: deleted_at(dir).ok(),
    })
}

/// 回收处里的会话 `sessions` 一共占多少字节：各个目录里每一个文件的长度加起来，链接只算它自己、不跟过去。这时已经不在了的
/// （恢复走了、清掉了）不算。
///
/// # Errors
///
/// 哪一个目录、文件读不了。
#[inline(never)]
pub fn bytes(root: &DataRoot, sessions: &[SessionId]) -> io::Result<u64> {
    let trash = root.trashed_sessions();
    let mut pending: Vec<_> = sessions
        .iter()
        .map(|session| trash.join(session.as_str()))
        .collect();
    let mut total: u64 = 0;
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            match entry.metadata() {
                Ok(found) if found.is_dir() => pending.push(entry.path()),
                Ok(found) => total = total.saturating_add(found.len()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(total)
}
