//! 发回去的思考被拒、记下不再回传，记一行运行日志（施工 AN-1，`internal/blueprint/session/actor.md`「运行日志」）。记下、重发
//! 是内核做的（`internal/blueprint/kernel/session.md`「思考被拒，去掉重发」），内核不记运行日志，这里照 `model.called` 上的那一格记。

use miyu_kernel::event::{Body, Event};

use crate::TARGET;

/// 这一批要落盘的事件里，`model.called` 记着 `thinking_dropped` 的，一条一行 `INFO thinking dropped`：哪一次请求、发给了谁、
/// 哪一家驱动、去掉了几块。会话编号在 span 上。供应商的原话、签名、思考的字不记（`log.md`）。
pub(super) fn note(events: &[Event]) {
    for event in events {
        let Body::ModelCalled(called) = &event.body else {
            continue;
        };
        let Some(dropped) = &called.thinking_dropped else {
            continue;
        };
        tracing::info!(
            target: TARGET,
            seen = called.seen.get(),
            endpoint = called.endpoint.as_ref().map(|endpoint| endpoint.as_str()),
            model = called.model.as_ref().map(|model| model.as_str()),
            driver = dropped.driver.as_str(),
            blocks = dropped.blocks,
            "thinking dropped"
        );
    }
}
