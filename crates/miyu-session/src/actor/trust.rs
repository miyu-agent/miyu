//! 关起来的会话里这一轮按什么判（施工 SEC-9，`internal/blueprint/session/actor.md`「运行日志」的 `turn trust`）：内核每收下一条
//! 输入，正在跑的这一轮按什么判和收下以前比，换了就记一行：开轮时算出来的一行，中途降下来的、桥换了沙盒开关的再一行。本人的
//! 会话不看它，不记。桥关掉了沙盒的会话（施工 SEC-10）照会话的级别跑，`why` 写 `unsandboxed`，中途谁说了话都不再记。

use miyu_kernel::id::TurnId;

use super::Actor;
use crate::TARGET;

/// 桥关掉了沙盒的会话里这一轮为什么照级别跑（施工 SEC-10）：同 [`miyu_kernel::session::Trust::as_str`] 并列的一种。
const UNSANDBOXED: &str = "unsandboxed";

/// 收下一条输入以前，正在跑的这一轮、照不照会话的级别跑、为什么。
pub(super) type Told = Option<(TurnId, bool, &'static str)>;

impl Actor {
    /// 这时正在跑的这一轮按什么判（[`Told`]）：桥关掉了沙盒的照级别，为什么是 `unsandboxed`；别的照这一轮谁叫的。
    pub(super) fn trust_now(&self) -> Told {
        let (turn, trust) = self.session.trust()?;
        Some(match self.session.sandboxed() {
            true => (turn, trust.trusted(), trust.as_str()),
            false => (turn, true, UNSANDBOXED),
        })
    }

    /// 内核收下一条输入以后：关起来的会话里这一轮和收下以前的 `before` 不一样的，记一行 `INFO turn trust`：回合编号、这一轮
    /// 照会话的级别跑（`trusted`）还是关着、为什么（`why`：`owner`、`trusted`、`member`、`judged`、`unprompted`，桥关掉了沙盒的
    /// 是 `unsandboxed`）。
    pub(super) fn tell_trust(&self, before: Told) {
        let now = self.trust_now();
        let Some((turn, trusted, why)) = now else {
            return;
        };
        if now == before || !self.guard.confined() {
            return;
        }
        tracing::info!(
            target: TARGET,
            turn = turn.started().get(),
            trusted,
            why,
            "turn trust"
        );
    }
}
