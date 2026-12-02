//! 场所会话的沙盒开关（施工 SEC-10，2026-12-03 项目主人定，`internal/blueprint/kernel/session.md`「这一轮谁叫的」）：每个会话一个，
//! 默认开。桥报了关掉的，关起来的会话里每一轮不管谁叫的、怎么叫的（群友、判官、看一眼、定时都算）都照会话的级别跑，
//! [`super::Trust`] 不再决定关不关。造会话时关掉的记在 `session.created` 的 `sandbox`；桥找回会话、改会话时报的和现在的
//! 不一样，记一条只写 `sandbox` 的 `session.policy_changed`，来回都能换。
//!
//! 照日志算（`configure.rs` 的 `Reference`）：后来的盖掉前面的，撤掉的回合里的也算（这是场所的设定，不是对话的一部分）。当场
//! 生效：派调用时照这一刻的（`tools.rs` 的 `dispatch`，后台任务下面的嵌套调用照 `nested.rs`），已经交给链的不追溯。哪些会话
//! 写得了由协议那一头查：只有关起来的会话、只有接这个平台的桥。

use super::action::Action;
use super::{Session, accepted};
use crate::event::{Body, PolicyChanged};
use crate::id::CommandId;
use crate::origin::By;
use crate::time::Timestamp;

impl Session {
    /// 场所会话的沙盒开着没有（施工 SEC-10）：`session.created` 的 `sandbox`，被后来带 `sandbox` 的 `session.policy_changed`
    /// 盖掉；没写过的开着。只读：执行器记运行日志时照它写为什么（`session/actor.md`「运行日志」的 `turn trust`）。
    #[must_use]
    pub fn sandboxed(&self) -> bool {
        self.reference.sandboxed()
    }

    /// 换场所会话的沙盒开关（施工 SEC-10）：和现在的一样的接受，什么都不记，编号照样记下；不一样的记一条
    /// `session.policy_changed`，只写 `sandbox`，`by` 是报的那个桥，回合进行中的带上这个回合。谁能写协议那一头查过。
    pub(super) fn set_sandbox(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        on: bool,
    ) -> Vec<Action> {
        if self.sandboxed() == on {
            self.recent.insert(id.clone(), Vec::new());
            return vec![accepted(id, Vec::new())];
        }
        let body = Body::PolicyChanged(Box::new(PolicyChanged {
            sandbox: Some(on),
            ..PolicyChanged::default()
        }));
        let event = self.record(at, by, Some(id.clone()), body);
        self.accept(id, vec![event.seq]);
        vec![Action::Append(vec![event])]
    }
}
