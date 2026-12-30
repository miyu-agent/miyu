//! 消息的事件（`internal/designs/03-事件模型.md` 第三节）。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::block::Block;
use crate::id::{CallId, Seq};
use crate::origin::By;

use super::VenueMessage;

/// `message.user`：人发来的消息，或另一个会话发来的消息。谁发的写在事件的 `by` 里。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageUser {
    /// 消息的内容，一串内容块：文字、图片、文件。
    pub blocks: Vec<Block>,
    /// 通讯平台上的一条消息（施工 O-13 上）：平台编号、引用、@ 了谁、带的东西、旁听。本机的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub venue: Option<VenueMessage>,
    /// 人敲的斜杠命令发出的这一句：人敲的那一行。命令模板、MCP 提示词展开成的（施工 X-14 上，`internal/blueprint/slash.md`
    /// 「模板」第 4 条），人敲 `/loop` 当场开的第一轮（施工 FX-15）。`blocks` 是发给模型的那段，模型照它看；
    /// 给人看的地方（时间线、撤销的回执、会话列表）照这一行。别的消息没有，不进请求。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<TypedCommand>,
    /// 人在头的输入框里用 `!` 打的一条命令（施工 SH-1 上，设计 57）：`blocks` 是一块字，就是那一行命令；核心在她听到它的那
    /// 一刻跑，结果记成 `shell.ran`。别的消息没有，不写。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shell: bool,
}

/// 人敲的一条斜杠命令（施工 X-14 上）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedCommand {
    /// 命令名。
    pub name: String,
    /// 人敲的那一行原文。
    pub text: String,
}

/// 人亲口说的一句（`internal/blueprint/kernel/history.md`「拿走什么」）：`message.user`，`by` 是主人；`by` 是人建的定时、
/// 带人敲的那一行的也算，那是人敲 `/loop` 当场开的第一轮（施工 FX-15）。撤销照它拿走、重做照它重发，撤销的回执照它挑那一句。
#[must_use]
pub fn said_by_the_person(event: &super::Event) -> bool {
    match (&event.body, &event.by) {
        (super::Body::MessageUser(_), By::Person(_)) => true,
        (super::Body::MessageUser(message), By::Schedule(schedule)) => {
            schedule.person && message.command.is_some()
        }
        _ => false,
    }
}

impl MessageUser {
    /// 给人看的那一行：斜杠命令模板展开成的是人敲的那一行，别的没有（照内容块）。
    #[must_use]
    pub fn typed(&self) -> Option<&str> {
        self.command.as_ref().map(|command| command.text.as_str())
    }

    /// 里面的字，几块接在一起：人用 `!` 打的命令（`shell`）就是那一行命令。
    #[must_use]
    pub fn text(&self) -> String {
        self.blocks
            .iter()
            .filter_map(|block| match block {
                Block::Text(text) => Some(text.text.as_str()),
                _ => None,
            })
            .collect()
    }
}

/// `message.assistant`：模型一次响应的完整内容，工具调用也在里面（03 E1）。
/// 哪个模型说的写在事件的 `by` 里。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageAssistant {
    /// 响应的内容，一串内容块：文字、思考、工具调用，照模型给出的先后。
    pub blocks: Vec<Block>,
    /// 发这次请求时，日志到第几条为止：这条回复就是看着它们写的。请求在路上时到的事件
    /// 序号比它大，投影时排在这条回复后面（03 第六节「照每次请求看到的范围排」）。
    pub seen: Seq,
    /// 响应中途被打断了。这时 `blocks` 只有已经收到的部分，参数没收全的工具调用不在里面
    /// （03 第五节）。只在被打断时写这一格；读的时候没有，就是没被打断。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupted: bool,
    /// 每一块在流里是第几块（`model.delta` 的 `index`），照 `blocks` 的先后（施工 9-8 上，视图投影照它给块起编号）。
    /// 空块、丢掉的工具调用不进回复，后面的块的位置和块号就错开了：只在错开时写，和位置一样的不写；以前的日志
    /// 没有这一格。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub indexes: Vec<usize>,
    /// 按需入口的显示目标，按调用编号记（施工 LL-3）。日志和模型回放里的工具块仍保留原名和参数。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tool_targets: BTreeMap<CallId, ToolTarget>,
}

/// 内核为一次按需入口调用确定的显示目标（施工 LL-3）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ToolTarget {
    /// 查这些可见工具的参数，按查询顺序记。
    Describe {
        /// 工具名。
        names: Vec<String>,
    },
    /// 通过入口调用一件工具。
    Invoke {
        /// 入口校验后实际调用的工具名。
        name: String,
    },
}

impl MessageAssistant {
    /// 留下的每一块在流里是第几块（`kept`，照留下的先后）写成 `indexes`：和位置一样的不写（施工 9-8 上）。
    #[must_use]
    pub fn indexes_for(kept: &[usize]) -> Vec<usize> {
        match kept.iter().copied().eq(0..kept.len()) {
            true => Vec::new(),
            false => kept.to_vec(),
        }
    }

    /// 第 `position` 块在流里是第几块：写了 `indexes` 的照它，没写的就是位置。
    #[must_use]
    pub fn index_of(&self, position: usize) -> usize {
        self.indexes.get(position).copied().unwrap_or(position)
    }
}

/// `message.withdrawn`：撤回排着队、她还没听到的消息（`02-内核.md` 第六节「排队的消息」）。
/// 谁撤回的写在事件的 `by` 里。撤回的消息和这一条都不进有效历史（03 第七节）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageWithdrawn {
    /// 撤回了哪几条 `message.user`，照序号的先后。
    pub messages: Vec<Seq>,
}

#[cfg(test)]
mod tests;
