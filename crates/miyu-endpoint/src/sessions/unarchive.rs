//! 把只读存档转成能接着聊的会话（施工 ARC-1，`internal/blueprint/protocol.md` 的 `session.unarchive`，设计
//! `58-会话导出和导入.md` 第三节第 5 条，2026-12-22 项目主人改定）。对任何存档都一样，不看它从哪来。
//!
//! 会话表拿着锁办完一整件，这期间谁都载入不了、给它发不了命令：
//!
//! 1. 没有这个会话的拒 `session_not_found`；不是存档的什么都不做：重发、已经转过的都是空操作；
//! 2. 场所不是本机的（群聊、通讯平台的私聊）拒 `archived`：它的快照是照本机会话借的，工具、权限、记忆范围都不是场所该有的，
//!    转了会被 `venue.session` 找回去、在群里用；
//! 3. 它派出去的子会话一层层往下，是存档的一起转；
//! 4. 正载入着的（有头开着看）先有计划地停下、从表里拿掉：存档载入时没有交记忆的端口。订阅着的头收到 `resync`、重新订阅时照
//!    新的标记再载入；不订阅、直接发话的也一样；
//! 5. 改标记从最深的子会话起，它自己最后：半路崩了它还是存档，再转一次接着转完。
//!
//! 人的头直接对存档说话的，办之前也先调这个（施工 ARC-2，`import::refused`），两条路是同一件事。
//!
//! 转完了每一个报一次会话列表的变化：`session.list` 那一项不再带 `archived`。

use std::sync::Arc;

use miyu_kernel::event::Body;
use miyu_kernel::id::SessionId;
use miyu_store::bundle;
use miyu_store::log::first_event;
use miyu_store::root::DataRoot;

use super::Sessions;
use super::delete::descendants;
use crate::Core;
use crate::list::LOCAL;
use crate::refusal::Refusal;

/// 运行日志的来源。
const TARGET: &str = "miyu::endpoint";

impl Sessions {
    /// 把存档 `id` 连它派出去的转成能接着聊的，照上面五步。回应 `{}` 之前标记都改好了、落了盘。
    pub(crate) async fn unarchive(&self, core: &Arc<Core>, id: &SessionId) -> Result<(), Refusal> {
        let mut open = self.open.lock().await;
        if !open.exists(core, id).await {
            return Err(Refusal::NOT_FOUND);
        }
        let (root, target) = (core.root.clone(), id.clone());
        let order = blocking(move || archives(&root, &target)).await?;
        for session in &order {
            if let Some(running) = open.running.remove(session)
                && running.handle.stop().await.is_err()
            {
                tracing::debug!(target: TARGET, session = session.as_str(), "already stopped");
            }
        }
        let (root, converting) = (core.root.clone(), order.clone());
        let (converted, outcome) = blocking(move || Ok(convert(&root, &converting))).await?;
        for session in &order[..converted] {
            core.listing.changed(core, session.clone());
        }
        outcome?;
        if converted > 0 {
            tracing::info!(target: TARGET, session = id.as_str(), sessions = converted, "archive converted");
        }
        Ok(())
    }
}

/// 要转的几个，照转的先后：`id` 派出去的里是存档的，最深的在前，它自己最后。`id` 不是存档的是空的。场所不是本机的拒。
fn archives(root: &DataRoot, id: &SessionId) -> Result<Vec<SessionId>, Refusal> {
    let archived = |session: &SessionId| bundle::archived(&root.session_dir(session));
    if !archived(id) {
        return Ok(Vec::new());
    }
    let first =
        first_event(&root.session_dir(id)).map_err(|error| crate::view::unread(id, error))?;
    let local =
        matches!(&first.body, Body::SessionCreated(created) if created.venue.as_str() == LOCAL);
    if !local {
        return Err(Refusal::ARCHIVED);
    }
    let family = descendants(root, id, false)?;
    Ok(family
        .into_iter()
        .rev()
        .filter(archived)
        .chain([id.clone()])
        .collect())
}

/// 照先后一个个改标记，碰上改不了的停在那里：交回改好了几个，和停下的原因。
fn convert(root: &DataRoot, order: &[SessionId]) -> (usize, Result<(), Refusal>) {
    for (at, session) in order.iter().enumerate() {
        if let Err(error) = bundle::unarchive(&root.session_dir(session)) {
            tracing::warn!(target: TARGET, session = session.as_str(), error = %error, "archive not converted");
            return (at, Err(Refusal::INTERNAL));
        }
    }
    (order.len(), Ok(()))
}

/// 在阻塞线程里做 `work`。
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(error) => {
            tracing::error!(target: TARGET, panic = error.is_panic(), "converting an archive panicked");
            Err(Refusal::INTERNAL)
        }
    }
}
