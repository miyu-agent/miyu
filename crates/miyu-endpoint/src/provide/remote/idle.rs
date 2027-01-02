//! 等纯工具扩展启动并确认当前登记（施工 LL-2，蓝图 `extensions.md`）。

use std::sync::Arc;

use crate::extensions::{Lease, State};
use crate::reverse::Peer;

use super::RemoteTool;

impl RemoteTool {
    /// 记下当前工具看到的整份登记，拒绝拿旧参数、访问类别或路径声明执行新登记的工具。
    pub(in crate::provide) fn with_idle(mut self, contract: Option<Arc<[u8]>>) -> Self {
        self.idle = contract;
        self
    }

    /// 常驻扩展照原来的连接查找。按需扩展的使用凭据跟着整个调用。
    pub(super) async fn connected(&self) -> Option<(Peer, Option<Lease>)> {
        let Some(contract) = self.idle.as_deref() else {
            return self.provided.peer(&self.package).map(|peer| (peer, None));
        };
        let core = self.stores.core.upgrade()?;
        let mut changed = core.extensions.subscribe();
        tokio::time::timeout(core.hello_wait, async {
            let lease = core.use_extension(&self.package).await?;
            loop {
                if !core.extension_use_current(&self.package, &lease) {
                    return None;
                }
                match core.extensions.status(&self.package).state {
                    State::Off | State::Stopped(_) => return None,
                    State::Starting { pid: Some(pid) } | State::Running { pid: Some(pid) }
                        if !lease.closing() =>
                    {
                        if let Some(peer) = self.provided.idle_peer(&self.package, pid, contract) {
                            return peer.map(|peer| (peer, Some(lease)));
                        }
                    }
                    _ => {}
                }
                match changed.recv().await {
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
                }
            }
        })
        .await
        .ok()?
    }
}
