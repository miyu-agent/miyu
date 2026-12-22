//! 回收处的四个方法（施工 TRI-2，`internal/blueprint/protocol.md`「`trash.list`」起四节，`store.md` 第 12 条）：列出、恢复、
//! 真删一组、清空。一个会话连同回收处里它的子孙是一组（[`Contents`]）。
//!
//! - 只给人的头（`connection/rights.rs`）。碰得到的和活动会话一样判（[`touches`]，施工 Y-2 上、VL-4）：本机的、没关起来的场所会话，
//!   关着、平台声明了主人、沙盒开关最后是关着的场所会话（施工 TRI-3），都照组长那份日志。碰不到的当没有：不列，恢复、真删回
//!   `session_not_found`，清空不动。日志第一条读不出来的认不出是谁的，同样不动，到了时限由核心起来时的过期清理收掉。
//! - 恢复要和删、载入互斥，在会话表里办（`sessions/restore.rs`）。
//! - 读磁盘、删目录都在阻塞线程里：组大的要读、删很多文件，列出、真删、清空在后台答（`methods/later.rs`）。

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_kernel::id::SessionId;
use miyu_store::recall::RecallIndexes;
use miyu_store::trash::{Contents, KEEP_DAYS, Stuck, Trashed, remove_group};

use crate::Core;
use crate::list::shown::{Shown, opened};
use crate::list::trashed;
use crate::methods::params;
use crate::refusal::Refusal;
use crate::sessions::{now, reaches};
use crate::wire::Request;

/// 运行日志的来源。
const TARGET: &str = "miyu::endpoint";

/// `trash.list` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListParams {
    /// 最多几组。
    #[serde(default)]
    limit: Option<usize>,
}

/// `trash.restore`、`trash.purge` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OneParams {
    /// 哪个会话：组长，或者组里的一个子会话。
    session: String,
}

/// `trash.clear` 的参数：一格都没有。写了别的（例如以为能指一个会话）不收，免得清多了。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearParams {}

/// 照方法办（`trash.restore` 照顺序答，另外三个在后台答）。
// 单拎成不内联的函数：平常没人碰回收处（`perf.md`「排函数」）。
#[inline(never)]
pub(crate) async fn call(core: &Arc<Core>, request: &Request) -> Result<Value, Refusal> {
    match request.method.as_str() {
        "trash.list" => list(core, params(request)?).await,
        "trash.restore" => restore(core, params(request)?).await,
        "trash.purge" => purge(core, params(request)?).await,
        "trash.clear" => {
            let ClearParams {} = params(request)?;
            clear(core).await
        }
        _ => Err(Refusal::UNKNOWN_METHOD),
    }
}

/// `trash.list`：各组的组长，照删的时刻从新到旧，最多 `limit` 个；`keep_days` 是留几天。先照每个会话的第一条认父子、排好、
/// 套上 `limit`，才整份读要交的那几组的日志。
async fn list(core: &Arc<Core>, params: ListParams) -> Result<Value, Refusal> {
    let (shown, window) = (Shown::of(core), crate::list::windows(core));
    let sessions = blocking(core, move |core| {
        let contents = look(core)?;
        let leaders = reachable(core, &shown, &contents).take(params.limit.unwrap_or(usize::MAX));
        Ok(trashed::list(core, &contents, leaders, &shown, &window))
    })
    .await?;
    Ok(json!({"sessions": sessions, "keep_days": KEEP_DAYS}))
}

/// `trash.restore`：见 `sessions/restore.rs`。挪回去的在后台接进回合库，不等人打开一次才搜得到。
async fn restore(core: &Arc<Core>, params: OneParams) -> Result<Value, Refusal> {
    let session = SessionId::parse(&params.session).map_err(|_| Refusal::BAD_PARAMS)?;
    let moved = core.sessions.restore(core, &session).await?;
    let ids: Vec<&str> = moved.iter().map(SessionId::as_str).collect();
    Ok(json!({"sessions": ids}))
}

/// `trash.purge`：不等时限，真删一组。有一个留不了用量的底、删不掉的，停在那里，它和比它浅的都留着，回 `internal_error`。
async fn purge(core: &Arc<Core>, params: OneParams) -> Result<Value, Refusal> {
    let session = SessionId::parse(&params.session).map_err(|_| Refusal::BAD_PARAMS)?;
    let removed = blocking(core, move |core| {
        let group = group(core, &look(core)?, &session)?;
        match remove_group(&core.root, &group, now()) {
            // 看过以后、拿到锁以前恢复走了，或者过期清理删了。
            Ok(0) => Err(Refusal::NOT_FOUND),
            Ok(removed) => {
                tracing::info!(target: TARGET, session = session.as_str(), removed, "trashed session purged");
                Ok(removed)
            }
            Err(stuck) => {
                not_purged(&stuck);
                Err(Refusal::INTERNAL)
            }
        }
    })
    .await?;
    Ok(json!({"removed": removed}))
}

/// `trash.clear`：碰得到的一组一组真删，删的时刻读不出来的也删。`removed`、`failed` 都数会话：真删了几个，还留着几个。
async fn clear(core: &Arc<Core>) -> Result<Value, Refusal> {
    let (removed, failed) = blocking(core, |core| {
        let (shown, contents) = (Shown::of(core), look(core)?);
        let (mut removed, mut failed) = (0, 0);
        for leader in reachable(core, &shown, &contents) {
            match remove_group(&core.root, &contents.group(&leader.session), now()) {
                Ok(gone) => removed += gone,
                Err(stuck) => {
                    not_purged(&stuck);
                    removed += stuck.removed;
                    failed += stuck.left;
                }
            }
        }
        tracing::info!(target: TARGET, removed, failed, "trash cleared");
        Ok((removed, failed))
    })
    .await?;
    Ok(json!({"removed": removed, "failed": failed}))
}

/// 看一眼回收处。日志第一条读不出来的各记一行 `DEBUG`：到了时限的过期清理会收，不扰人。
pub(crate) fn look(core: &Core) -> Result<Contents, Refusal> {
    let contents = Contents::read(&core.root).map_err(|error| {
        tracing::warn!(target: TARGET, error = %error, "trash not read");
        Refusal::INTERNAL
    })?;
    for (session, error) in &contents.unread {
        tracing::debug!(target: TARGET, session = session.as_str(), error = error.as_str(), "trashed session not recognized");
    }
    Ok(contents)
}

/// 人的头碰得到的各组的组长，先后同 [`Contents::leaders`]。要一个判一个：带 `limit` 的列出，够数了后面的不判。
fn reachable<'a>(
    core: &'a Core,
    shown: &'a Shown,
    contents: &'a Contents,
) -> impl Iterator<Item = &'a Trashed> + 'a {
    let leaders = contents.leaders().into_iter();
    leaders.filter(|leader| touches(core, shown, leader))
}

/// 会话 `session` 和回收处里它的子孙，它自己在最前。没有它的、它那一组的组长人的头碰不到的，回 `session_not_found`。
pub(crate) fn group(
    core: &Core,
    contents: &Contents,
    session: &SessionId,
) -> Result<Vec<SessionId>, Refusal> {
    match contents.leader_of(session) {
        Some(leader) if touches(core, &Shown::of(core), leader) => Ok(contents.group(session)),
        _ => Err(Refusal::NOT_FOUND),
    }
}

/// 人的头碰不碰得到这一组：照组长判，和活动的会话同一个判法（`sessions/confined.rs` 的 `reachable`），人删得掉的，删了以后也看得到、
/// 恢复得了（施工 TRI-3）。沙盒开关要读组长的整份日志，只在关着、平台声明了主人时读：本机的、没关起来的不多读。
fn touches(core: &Core, shown: &Shown, leader: &Trashed) -> bool {
    let venue = leader.venue.as_str();
    reaches(core, None, venue, leader.confined)
        || (shown.operator(venue).is_some()
            && opened(leader.confined, trashed::unsandboxed(core, &leader.session)))
}

/// 揭掉会话 `session` 在各个人格的回合库里的墓碑（[`RecallIndexes::unbury_session`]）：恢复、导入都在别人载入得了它之前做。回合库是
/// 派生的，揭不掉的记一行，不挡。
#[inline(never)]
pub(crate) fn unbury(recall: &RecallIndexes, session: &SessionId) {
    if let Err(error) = recall.unbury_session(session) {
        tracing::warn!(target: TARGET, session = session.as_str(), error = %error, "memory index not updated");
    }
}

/// 一组没删完，记一行。
fn not_purged(stuck: &Stuck) {
    tracing::warn!(
        target: TARGET,
        session = stuck.session.as_str(),
        error = stuck.error.as_str(),
        "trashed session not purged"
    );
}

/// 在阻塞线程里做 `work`；panic 了的记一行，回 `internal_error`。
async fn blocking<T: Send + 'static>(
    core: &Arc<Core>,
    work: impl FnOnce(&Core) -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    let core = Arc::clone(core);
    match tokio::task::spawn_blocking(move || work(&core)).await {
        Ok(done) => done,
        Err(error) => {
            tracing::error!(target: TARGET, panic = error.is_panic(), "trash panicked");
            Err(Refusal::INTERNAL)
        }
    }
}
