//! 场所会话的沙盒开关（施工 SEC-10，2026-12-03 项目主人定，`internal/blueprint/venues.md`「`venue.session`」）：每个会话一个，
//! 默认开。`venue.session`、`session.configure` 都收同一格 `sandbox`：`false` 是关掉，关起来的会话里每一轮不管谁叫的都照会话的
//! 级别跑；`true` 是开回来。
//!
//! 谁能写：只有接这个场所平台的桥（核心拉起的、清单 `[connection] platform` 写了这个平台的包，带 `act_for_external`），和
//! `session.send` 的 `as.trusted` 是同一道担保；别的连接写了照没批 `act_for_external` 拒。没关起来的会话（主人本人的私聊）
//! 本来就照级别跑，桥报了不理、什么都不记。

use std::sync::Arc;

use miyu_kernel::id::{CommandId, SessionId};
use miyu_kernel::session::{Command, Outcome};

use super::bridge::{self, bridge};
use crate::Core;
use crate::hello::Caller;
use crate::refusal::Refusal;

/// 命令编号接在请求的编号后面的那一段：造会话、换语音上限、别的设置已经用了原来的和别的后缀。
const SUFFIX: &str = "sandbox";

/// 连接 `caller` 能不能给场所是 `venue` 的会话写 `sandbox`：接这个平台的桥才行，别的照没批 `act_for_external` 拒。
///
/// # Errors
///
/// 不是平台桥、桥的清单里没有这个平台：`needs_approval`（`act_for_external`）。
pub(crate) fn writer(core: &Core, caller: &Caller, venue: &str) -> Result<(), Refusal> {
    match bridge(core, caller) {
        Some(found) if found.platforms(core).holds(venue) => Ok(()),
        _ => Err(bridge::refused()),
    }
}

/// 找回、改的场所会话 `session` 照桥这次报的开关 `on` 认：和记过的不一样内核记一条 `session.policy_changed`，`by` 是报的桥；
/// 一样的什么都不记。命令编号接 `/sandbox`。谁能写调的一方先查过（[`writer`]），没关起来的会话调的一方不交过来。
///
/// # Errors
///
/// 内核拒了：照内核的原因；会话停了：`stopped`。
pub(crate) async fn switch(
    core: &Arc<Core>,
    caller: &Caller,
    command: &CommandId,
    (session, handle): (&SessionId, &miyu_session::Handle),
    on: bool,
) -> Result<(), Refusal> {
    let id = CommandId::parse(&format!("{}/{SUFFIX}", command.as_str()))
        .map_err(|_| Refusal::BAD_PARAMS)?;
    let by = crate::appending::recorder(caller)?;
    match handle.command(id, by, Command::SetSandbox { on }).await {
        Ok(Outcome::Accepted { .. }) => Ok(()),
        Ok(Outcome::Rejected { reason, about }) => Err(Refusal::kernel_about(reason, &about)),
        Ok(_) => Err(Refusal::INTERNAL),
        Err(_) => {
            core.sessions.forget(session).await;
            Err(Refusal::STOPPED)
        }
    }
}
