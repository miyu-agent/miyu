//! 客户端检索的历史回放（施工 LL-4，蓝图 `anthropic.md`）。

use std::collections::{BTreeMap, BTreeSet};

use miyu_kernel::block::Block;
use miyu_kernel::id::CallId;
use miyu_kernel::request::{Message, ToolSpec};
use miyu_kernel::tool::PLUGIN_SEARCH;

use super::wire::Part;
use crate::Discovery;

/// 只认历史中由真实查询调用产生的 JSON 结果，只引用当前声明完全一致的候选。
pub(super) struct Search<'a> {
    tools: BTreeMap<&'a str, &'a ToolSpec>,
    pending: BTreeSet<CallId>,
}

impl<'a> Search<'a> {
    pub(super) fn new(discovery: &'a Discovery) -> Self {
        Self {
            tools: discovery
                .tools
                .iter()
                .map(|tool| (tool.name.as_str(), tool))
                .collect(),
            pending: BTreeSet::new(),
        }
    }

    /// 跟着消息先后记查询和结果。已编码的前缀也走一遍，以便接着编尚未收到结果的查询。
    pub(super) fn observe(&mut self, message: &Message) -> bool {
        match message {
            Message::Assistant { blocks } => {
                for block in blocks {
                    if let Block::ToolCall(call) = block {
                        if call.name == PLUGIN_SEARCH {
                            self.pending.insert(call.call_id);
                        } else {
                            self.pending.remove(&call.call_id);
                        }
                    }
                }
                false
            }
            Message::Tool { call_id, .. } => self.pending.remove(call_id),
            Message::User { .. } => false,
        }
    }

    /// 一个成功查询返回一块 JSON。其余格式仍照普通结果写。
    pub(super) fn references(&self, blocks: &[Block]) -> Option<Vec<Part>> {
        let [Block::Text(text)] = blocks else {
            return None;
        };
        let found = serde_json::from_str::<Vec<ToolSpec>>(&text.text).ok()?;
        Some(
            found
                .into_iter()
                .filter(|tool| self.tools.get(tool.name.as_str()) == Some(&tool))
                .map(|tool| Part::ToolReference {
                    tool_name: tool.name,
                })
                .collect(),
        )
    }
}
