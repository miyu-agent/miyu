//! 关起来的会话里这一轮按什么判（施工 SEC-9，`internal/blueprint/session/actor.md`「运行日志」的 `turn trust`）：内核每收下一条
//! 输入，正在跑的这一轮是谁叫的和收下以前比，换了就记一行：开轮时算出来的一行，中途降下来的再一行。本人的会话不看它，不记。

use miyu_kernel::id::TurnId;
use miyu_kernel::session::Trust;

use super::Actor;
use crate::TARGET;

/// 收下一条输入以前，正在跑的这一轮和它算哪种。
pub(super) type Told = Option<(TurnId, Trust)>;

impl Actor {
    /// 这时正在跑的这一轮和它算哪种（[`Told`]）。
    pub(super) fn trust_now(&self) -> Told {
        self.session.trust()
    }

    /// 内核收下一条输入以后：关起来的会话里这一轮和收下以前的 `before` 不一样的，记一行 `INFO turn trust`：回合编号、这一轮
    /// 照会话的级别跑（`trusted`）还是关着、为什么（`why`：`owner`、`trusted`、`member`、`judged`、`unprompted`）。
    pub(super) fn tell_trust(&self, before: Told) {
        let now = self.trust_now();
        let Some((turn, trust)) = now else {
            return;
        };
        if now == before || !self.guard.confined() {
            return;
        }
        tracing::info!(
            target: TARGET,
            turn = turn.started().get(),
            trusted = trust.trusted(),
            why = trust.as_str(),
            "turn trust"
        );
    }
}
