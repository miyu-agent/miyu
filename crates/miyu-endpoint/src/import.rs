//! `session.import {blob | path, archive?}`（施工 SE-1 下，设计 `58-会话导出和导入.md` 第二、三节，`internal/blueprint/protocol.md`
//! 「`session.import`」）：把 `session.export` 打的原始包导进这个数据根。
//!
//! - 包从哪来：头先 `blob.put` 传上来交 `blob`；本机的头（命令行）直接给 `path`（绝对路径）。两样只写一样。
//! - 先核对再落盘（[`miyu_store::bundle::import`]）：坏了什么都不留；同编号、内容一样的当导过了跳过，不一样的拒。
//! - `archive: true` 的是只读存档（迁移程序导旧版的会话都这样）；包里写了存档的照样是存档。存档能翻、能搜；人对它说话
//!   就先转成普通会话再办（[`refused`]，施工 ARC-2），也可以用 `session.unarchive` 光转（施工 ARC-1，`sessions/unarchive.rs`）。
//! - 回收处里有同编号的（删了以后导回来，施工 TRI-1）：旧条目的日志是包的开头才导，不是的拒 `session_exists`；落盘以后，
//!   包里每个会话在回收处的旧条目是活动会话日志开头的，附件挪回活动会话、旧条目删掉（[`trash::forget_superseded`]），
//!   早就两处并存的也这样自愈；收不掉的留着、记一条警告。
//! - 导完：新落盘的会话先揭掉删它时埋的墓碑（施工 TRI-2），在后台接进回合库，不等人打开一次才搜得到；会话列表推一条变化。
//! - 只给人的头（`connection/rights.rs`）：包是外面来的，导进来就是这个人的会话。

use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_kernel::id::{ContentHash, SessionId};
use miyu_store::blob::Blobs;
use miyu_store::bundle::{self, ImportError, Marker};
use miyu_store::root::DataRoot;
use miyu_store::trash::{self, Superseded};

use crate::Core;
use crate::hello::Caller;
use crate::methods;
use crate::refusal::Refusal;
use crate::wire::Request;

/// 运行日志的来源。
const TARGET: &str = "miyu::endpoint";

/// `session.import` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ImportParams {
    /// 先 `blob.put` 传上来的包。
    #[serde(default)]
    blob: Option<String>,
    /// 本机的包，绝对路径。
    #[serde(default)]
    path: Option<PathBuf>,
    /// 导成只读存档。
    #[serde(default)]
    archive: bool,
}

/// `session.import`：见模块的说明。回应 `{"main", "sessions", "present"}`：包的主会话、这一次新导进来的、早就在的。
pub(crate) async fn import(core: &Arc<Core>, params: ImportParams) -> Result<Value, Refusal> {
    let root = core.root.clone();
    let bundle = match (params.blob, params.path) {
        (Some(blob), None) => {
            let hash = ContentHash::parse(&blob).map_err(|_| Refusal::BAD_PARAMS)?;
            let path = Blobs::new(root.blobs()).path(&hash);
            if path.symlink_metadata().is_err() {
                return Err(Refusal::UNKNOWN_ATTACHMENT);
            }
            path
        }
        (None, Some(path)) if path.is_absolute() => path,
        _ => return Err(Refusal::BAD_PARAMS),
    };
    let marker = Marker {
        archive: params.archive,
        ..Marker::default()
    };
    let recall = Arc::clone(&core.memory.turns);
    let done = tokio::task::spawn_blocking(move || {
        let done = bundle::import(
            &bundle,
            &root.sessions_dir(),
            &root.trashed_sessions(),
            &Blobs::new(root.blobs()),
            &marker,
        )
        .map_err(refused_import)?;
        // 删了又导回来的（施工 TRI-2）：删的时候在回合库里埋了墓碑，不揭掉的话接不回去、一直搜不到。
        for session in &done.added {
            crate::trash::unbury(&recall, session);
        }
        for session in &done.manifest.sessions {
            match trash::forget_superseded(&root, &session.id) {
                Ok(Superseded::Absent) => {}
                outcome => trashed_copy(&session.id, outcome),
            }
        }
        Ok::<_, Refusal>(done)
    })
    .await
    .map_err(|_| Refusal::INTERNAL)??;
    for session in &done.added {
        core.listing.changed(core, session.clone());
    }
    if !done.added.is_empty() {
        core.memory.index_placed(done.added.clone());
    }
    tracing::info!(
        target: TARGET,
        session = done.manifest.main.as_str(),
        added = done.added.len(),
        present = done.present.len(),
        archive = params.archive,
        "sessions imported"
    );
    let ids = |list: &[SessionId]| {
        list.iter()
            .map(|id| id.as_str().to_string())
            .collect::<Vec<_>>()
    };
    Ok(json!({
        "main": done.manifest.main,
        "sessions": ids(&done.added),
        "present": ids(&done.present),
    }))
}

/// 回收处里有同编号旧条目的会话收没收掉，记一条（施工 TRI-1）。
// 单拎成不内联的函数：回收处里几乎从来没有同编号的（`perf.md`「排函数」）。
#[inline(never)]
fn trashed_copy(session: &SessionId, outcome: std::io::Result<Superseded>) {
    match outcome {
        Ok(Superseded::Cleared) => tracing::info!(
            target: TARGET,
            session = session.as_str(),
            "trashed copy cleared after import"
        ),
        Ok(Superseded::Kept) => tracing::info!(
            target: TARGET,
            session = session.as_str(),
            "trashed copy kept: its log is not the start of the session's"
        ),
        Ok(Superseded::Absent) => {}
        Err(error) => tracing::warn!(
            target: TARGET,
            session = session.as_str(),
            error = %error,
            "trashed copy not cleared after import"
        ),
    }
}

/// 导入失败照哪一种拒。
fn refused_import(error: ImportError) -> Refusal {
    match error {
        ImportError::Bad(why) => {
            tracing::warn!(target: TARGET, error = why.as_str(), "bundle not read");
            Refusal::BAD_BUNDLE
        }
        ImportError::Mismatch(why) => {
            tracing::warn!(target: TARGET, error = why.as_str(), "bundle mismatch");
            Refusal::BUNDLE_MISMATCH
        }
        ImportError::TooNew(_) => Refusal::BUNDLE_TOO_NEW,
        ImportError::Exists(session) => Refusal::session_exists(session.as_str()),
        ImportError::Io(error) => {
            tracing::warn!(target: TARGET, error = %error, "bundle not imported");
            Refusal::INTERNAL
        }
    }
}

/// 这个会话是不是导进来的只读存档（[`bundle::archived`]）。
pub(crate) fn archived(root: &DataRoot, session: &SessionId) -> bool {
    bundle::archived(&root.session_dir(session))
}

/// 改会话、对只读存档要过 [`refused`] 的方法清单（设计 58 第三节第 3 条，`schedule.add` 另看 `target.session`）。
pub(crate) const CHANGING: &[&str] = &[
    "session.send",
    "session.interrupt",
    "session.withdraw",
    "session.revert",
    "session.unrevert",
    "session.redo",
    "session.compact",
    "session.clear",
    "session.configure",
    "session.fork",
    "session.respond",
    "session.answer",
    "session.set_permission_level",
    "session.set_workspace",
    "session.set_state",
    "command.run",
    "job.stop",
];

/// 改会话的方法照到的是只读存档的（设计 58 第三节第 3 条，施工 ARC-2 改）：人的头接着聊的（说话、`!` 跑命令、撤销、恢复、重做、
/// 压缩、清空、分叉、换配置、换权限级别和工作目录、跑斜杠命令、定时任务指到它），先转成普通会话再放行，转不成的照
/// `session.unarchive` 拒；参数读不成的不转，放过去由方法自己报。别的都拒 `archived`：打断、退回、回答、停任务这些，存档里
/// 没有正在进行的；扩展（连平台桥）调的。读的、删的、改标题的不在清单里，照常。没写会话、会话编号不合写法的交给方法自己报。
///
/// `schedule.add` 的会话不经第 4 道，碰不碰得到要到方法里才判。人的头碰不到的一定是场所会话，场所会话的存档
/// `Sessions::unarchive` 一律不转，所以碰不到的也不会在这里先被转掉。
pub(crate) async fn refused(
    core: &Arc<Core>,
    caller: &Caller,
    request: &Request,
) -> Option<Refusal> {
    let session = changed(request)?;
    if !archived(&core.root, &session) {
        return None;
    }
    if caller.package.is_some() {
        return Some(Refusal::ARCHIVED);
    }
    match methods::continuing(request) {
        None => Some(Refusal::ARCHIVED),
        Some(false) => None,
        // 一个存档只走一次，单拎出去（施工 LW-8，`miyu_kernel::apart`）。
        Some(true) => miyu_kernel::apart::future(core.sessions.unarchive(core, &session))
            .await
            .err(),
    }
}

/// 这个请求要改哪个会话；不是改会话的、没写会话、不合写法的没有。
fn changed(request: &Request) -> Option<SessionId> {
    let method = request.method.as_str();
    let session = if CHANGING.contains(&method) {
        request.params.get("session")
    } else if method == "schedule.add" {
        request.params.get("target")?.get("session")
    } else {
        None
    }?;
    SessionId::parse(session.as_str()?).ok()
}

#[cfg(test)]
mod tests;
