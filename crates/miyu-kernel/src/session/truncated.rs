//! 回复写到了输出上限（施工 3-10，`internal/blueprint/kernel/session.md`「回复怎么收」）。
//!
//! 驱动说照常说完、却是写到上限停的（[`crate::accumulate::Delta::Truncated`]）：回复里的工具调用一个都不派，回复记成
//! 被打断的（`call/settle.rs`）。只截在正文里的照被打断的回复接着写（`reply_cut`，会接着写的供应商从断处续写）；截掉了
//! 调用、什么正文都没写出来的，告诉她拆小了接着做（`output_limit`）。马上再请求，不等、不算步数。
//!
//! 连着写到上限几次都照这样接着（施工 TO-2，2026-12-07 项目主人定）：原来连着三次以后第四次照出错收、结束这一轮，很长的
//! 编辑会被拦腰截断。不想再接的，人打断。

use super::Session;
use super::action::Action;
use super::call::Truncation;
use super::turn::Stage;
use crate::event::{Body, Event};
use crate::id::CommandId;
use crate::origin::By;
use crate::time::Timestamp;

impl Session {
    /// 写到上限的回复已经记下（`events`）：跟一条事实，回合回到「准备好」，落了盘照有效历史再请求。
    pub(super) fn truncated(
        &mut self,
        at: Timestamp,
        cause: Option<CommandId>,
        mut events: Vec<Event>,
        truncation: Truncation,
    ) -> Vec<Action> {
        let fact = match truncation {
            Truncation::Text => Some(self.policy.facts.reply_cut()),
            Truncation::Work => self.policy.facts.output_limit(),
        };
        if let Some(fact) = fact {
            events.push(self.record(at, By::Kernel, cause, Body::ContextInjected(fact)));
        }
        if let Some(turn) = self.turn.as_mut() {
            turn.answered();
            turn.retrying = true;
            turn.stage = Stage::Ready;
        }
        events.extend(self.refresh_facts(at));
        vec![Action::Append(events)]
    }
}
