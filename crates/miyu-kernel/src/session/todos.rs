//! 待办（施工 D-3，`internal/blueprint/kernel/session.md`「待办」）：当前的清单由有效历史另记的那张表算（`history/todos.rs`），
//! 这里管交给头的那一份。
//!
//! - 变了才推：落了盘、推完事件以后，当前的清单和上次告诉头的那份不一样，推一条瞬时的 `todos.changed`。写了、撤销、恢复都
//!   走这一条。
//! - 先落盘，后推送：还没落盘的事件里有换待办、撤销、恢复的，等它们落了盘再比，头看到的清单一定是磁盘上有的。
//! - 造会话时告诉过头的是空的；载入时当已经告诉过当前那份（头订阅时从回应里拿，`protocol.md` 的 `subscribe`）。

use super::action::{Action, Reason};
use super::{Session, rejected};
use crate::event::{
    Body, Effect, Event, Todo, TodosChanged, TodosCleared, Transient, TransientBody,
};
use crate::history::clears;
use crate::id::CommandId;
use crate::origin::By;
use crate::time::Timestamp;

impl Session {
    /// 当前的待办，照先后：没写过、清空了、写过的都撤掉了的是空的。协议照它回 `subscribe`。
    pub fn todos(&self) -> Vec<Todo> {
        self.history
            .todos()
            .map(<[Todo]>::to_vec)
            .unwrap_or_default()
    }

    /// 人清掉待办（施工 D-3 再补；原来是 `/todo clear` 叫的，2026-12-09 撤掉了，现在核心不再发这条命令）：当前没有的拒绝，`nothing_to_clear`；有的记一条 `todos.cleared`（回合进行中的
    /// 带上这个回合），落了盘回应、推一份空的。
    pub(super) fn clear_todos(&mut self, id: CommandId, by: By, at: Timestamp) -> Vec<Action> {
        if self.todos().is_empty() {
            return vec![rejected(id, Reason::NothingToClear)];
        }
        let event = self.record(
            at,
            by,
            Some(id.clone()),
            Body::TodosCleared(TodosCleared {}),
        );
        self.accept(id, vec![event.seq]);
        vec![Action::Append(vec![event])]
    }

    /// 落了盘以后：当前的待办和上次告诉头的不一样，推一条 `todos.changed`，记下这一份。还有没落盘的事件会动待办的，先不推。
    pub(super) fn todos_changed(&mut self, at: Timestamp) -> Option<Action> {
        if self.unstored.iter().any(touches_todos) {
            return None;
        }
        let todos = self.todos();
        // 因为全部做完而清空的，带上做完的那一份（施工 D-3 补）。连它一起比（施工 9-8 九补）：没写过就一次全做完的，清单前后
        // 都是空的，以前当没变、不推，头拿不到做完的那一份。
        let done = match todos.is_empty() {
            true => self.history.todos_finished().to_vec(),
            false => Vec::new(),
        };
        if todos == self.told_todos && done == self.told_done {
            return None;
        }
        self.told_todos = todos.clone();
        self.told_done = done.clone();
        Some(Action::PushTransient(Transient {
            at,
            turn: self.turn.as_ref().map(|turn| turn.id),
            by: By::Kernel,
            cause: None,
            body: TransientBody::TodosChanged(TodosChanged { todos, done }),
        }))
    }
}

/// 这一条会不会动当前的待办：换了一份的工具结果、清掉的（施工 D-3 再补）、撤销、恢复。
fn touches_todos(event: &Event) -> bool {
    if clears(event) {
        return true;
    }
    match &event.body {
        Body::ToolResult(result) => result
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::TodoWritten(_))),
        Body::TurnReverted(_) | Body::TurnUnreverted(_) => true,
        _ => false,
    }
}
