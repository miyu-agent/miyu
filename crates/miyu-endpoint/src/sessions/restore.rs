//! 恢复删了的会话（施工 TRI-2，`internal/blueprint/protocol.md` 的 `trash.restore`，`store.md` 第 12 条第 5 款）。
//!
//! 会话表拿着锁办完，同删会话（`delete.rs`）：这期间谁都载入不了它们、删不了别的。一组从最深的子孙挪起，它自己最后：半路崩了、
//! 出错了，它还在回收处里、列得出来，再恢复一次接着挪完。挪每一个之前先揭掉它在回合库里的墓碑：揭在能载入之前，载入时、后台
//! 接回去时才会从头补一遍。

use std::sync::Arc;

use miyu_kernel::id::SessionId;
use miyu_store::trash::{self, RestoreError};

use super::Sessions;
use crate::Core;
use crate::refusal::Refusal;
use crate::trash::{group, look, unbury};

impl Sessions {
    /// 把会话 `id` 连同回收处里它的子孙挪回原处，交回挪回去的，它自己在最前。挪回去的（出错时出错以前的也算）各报一次会话列表的
    /// 变化，在后台接回回合库。
    #[inline(never)]
    pub(crate) async fn restore(
        &self,
        core: &Arc<Core>,
        id: &SessionId,
    ) -> Result<Vec<SessionId>, Refusal> {
        let _open = self.open.lock().await;
        let (at, id) = (Arc::clone(core), id.clone());
        let done = tokio::task::spawn_blocking(move || {
            let group = group(&at, &look(&at)?, &id)?;
            let recall = &at.memory.turns;
            let (moved, refusal) =
                match trash::restore(&at.root, &group, |session| unbury(recall, session)) {
                    Ok(moved) => (moved, None),
                    Err(RestoreError::Missing) => return Err(Refusal::NOT_FOUND),
                    Err(RestoreError::Exists(session)) => {
                        return Err(Refusal::session_exists(session.as_str()));
                    }
                    Err(RestoreError::Io {
                        session,
                        error,
                        moved,
                    }) => {
                        tracing::warn!(target: "miyu::endpoint", session = session.as_str(), error = %error, "session not restored");
                        (moved, Some(Refusal::INTERNAL))
                    }
                };
            for session in &moved {
                tracing::info!(target: "miyu::endpoint", session = session.as_str(), "session restored");
                at.listing.changed(&at, session.clone());
            }
            if !moved.is_empty() {
                at.memory.index_placed(moved.clone());
            }
            refusal.map_or(Ok(moved), Err)
        })
        .await;
        done.unwrap_or_else(|error| {
            tracing::error!(target: "miyu::endpoint", panic = error.is_panic(), "restore panicked");
            Err(Refusal::INTERNAL)
        })
    }
}
