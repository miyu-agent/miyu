//! 回收处里的会话写成会话列表的一项（施工 TRI-2，`trash.list`）：和 `session.list` 同一套算法读日志、同一个写法
//! （[`Listed::to_json`]），另加删的时刻 `deleted_at`、整组占多少字节 `bytes`、带着几个子孙 `children`。
//!
//! 每次都整份读：删了的不写进会话列表的索引，写了 `session.list` 认父子、加 token 时会把它们算进去。`tokens` 同 `session.list`，连同
//! 子孙的，所以一组的每一份日志都要读。

use miyu_kernel::id::{Seq, SessionId};
use miyu_store::index::{Link, Row};
use miyu_store::log::{Flow, OpenError, first_event, read_range_only};
use miyu_store::trash::{Contents, Trashed, bytes};

use serde_json::{Value, json};

use super::shown::Shown;
use super::{Listed, context, defaults, tokens, whole};
use crate::Core;

/// 沙盒开关后来换了的那一种事件（[`Row::see`] 照它换 `unsandboxed`）。
const SWITCHED: &[&str] = &["session.policy_changed"];

/// 回收处里的会话 `session` 的沙盒开关最后是不是关着的（施工 TRI-3）：和活动的会话同一个算法（[`Row::see`]）。删了的不在会话列表的
/// 索引里，要把它的日志从头读到末尾，只解换开关的那一种事件。读不到末尾的（日志坏了，读的这一会儿恢复走了）说不清后来有没有
/// 开回来，当开着，记一行 `DEBUG`。
#[inline(never)]
pub(crate) fn unsandboxed(core: &Core, session: &SessionId) -> bool {
    let dir = core.root.trashed_sessions().join(session.as_str());
    let last = || -> Result<bool, OpenError> {
        let Some(mut row) = Row::new(session.clone(), &first_event(&dir)?) else {
            return Ok(false);
        };
        read_range_only(&dir, Seq::FIRST, None, SWITCHED, |events| {
            events.iter().for_each(|event| row.see(event));
            Flow::Go
        })?;
        Ok(row.unsandboxed)
    };
    last().unwrap_or_else(|error| {
        tracing::debug!(target: "miyu::endpoint", session = session.as_str(), error = %error, "trashed session sandbox switch not read");
        false
    })
}

/// 各组写成一项，照 `leaders` 的先后。读的这一会儿里没了的（恢复走了、清掉了）不写。`shown`、`window` 同 `session.list`。
#[inline(never)]
pub(crate) fn list<'a>(
    core: &Core,
    contents: &Contents,
    leaders: impl Iterator<Item = &'a Trashed>,
    shown: &Shown,
    window: &dyn Fn(&str, &str) -> Option<u64>,
) -> Vec<Value> {
    let trash = core.root.trashed_sessions();
    let (mut listed, mut extras) = (Vec::new(), Vec::new());
    // 组长的父会话可能还在（单删了一个子会话）：追默认工作区要认得活动的会话。
    let mut links = core.index().links().unwrap_or_default();
    for leader in leaders {
        let group = contents.group(&leader.session);
        let mut first = None;
        for session in &group {
            let dir = trash.join(session.as_str());
            let Some(row) = whole(&dir, session.clone(), None, None, &|_| true) else {
                continue;
            };
            let link = Link {
                parent: row.parent.clone(),
                tokens: row.tokens,
            };
            links.insert(session.clone(), link);
            if *session == leader.session {
                first = Some(row);
            }
        }
        let Some(row) = first else {
            continue;
        };
        let mut one = Listed::new(row, false, &trash.join(leader.session.as_str()));
        one.listed_by = shown.by(&one.venue).map(str::to_string);
        listed.push(one);
        extras.push((leader, group));
    }
    tokens::fill(&mut listed, &links);
    defaults::fill(&mut listed, &links, &core.root);
    context::fill(&mut listed, window);
    listed
        .iter()
        .zip(extras)
        .map(|(one, (leader, group))| {
            let mut item = one.to_json();
            if let Some(at) = leader.deleted_at {
                item["deleted_at"] = json!(at);
            }
            match bytes(&core.root, &group) {
                Ok(bytes) => item["bytes"] = json!(bytes),
                Err(error) => {
                    tracing::warn!(target: "miyu::endpoint", session = one.id.as_str(), error = %error, "trashed session not measured");
                }
            }
            item["children"] = json!(group.len() - 1);
            item
        })
        .collect()
}
