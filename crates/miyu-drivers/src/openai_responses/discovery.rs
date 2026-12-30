//! 客户端工具检索（施工 LL-4）。线上的检索项和普通函数调用分开验证。

use std::collections::BTreeSet;

use miyu_kernel::accumulate::{Delta, Kind};
use miyu_kernel::block::{Block, ToolCall};
use miyu_kernel::id::CallId;
use miyu_kernel::request::{Message, Request, ToolSpec};
use miyu_kernel::tool::PLUGIN_SEARCH;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::wire::{DeferredTool, Typed};
use super::{FAMILY, private};

pub(super) const ITEM: &str = "tool_search_call";

/// 普通函数调用的私有数据。
#[derive(Serialize)]
pub(super) struct FunctionId<'a> {
    pub(super) call_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) namespace: Option<&'a str>,
}

#[derive(Deserialize, Serialize)]
struct SearchId<'a> {
    call_id: &'a str,
    kind: &'a str,
}

/// 只在收到完整的客户端项时交给内核，服务端检索和重复的收尾事件都不交。
pub(super) fn settled(
    item: &Value,
    index: usize,
    seen: &mut BTreeSet<String>,
) -> Option<[Delta; 4]> {
    if item["execution"] != "client" || item["status"] != "completed" {
        return None;
    }
    let id = item["call_id"].as_str().filter(|id| !id.is_empty())?;
    let arguments = item["arguments"].as_object()?;
    let text = serde_json::to_string(arguments).ok()?;
    if !seen.insert(id.to_string()) {
        return None;
    }
    Some([
        Delta::Start {
            index,
            kind: Kind::ToolCall {
                name: PLUGIN_SEARCH.into(),
            },
        },
        Delta::Private {
            index,
            private: private(&SearchId {
                call_id: id,
                kind: ITEM,
            }),
        },
        Delta::Text { index, text },
        Delta::End { index },
    ])
}

fn search_id(call: &ToolCall) -> Option<&str> {
    if call.name != PLUGIN_SEARCH {
        return None;
    }
    let private = call
        .private
        .as_ref()
        .filter(|p| p.driver.as_str() == FAMILY)?;
    let found: SearchId<'_> = serde_json::from_str(private.data.get()).ok()?;
    (found.kind == ITEM && !found.call_id.is_empty()).then_some(found.call_id)
}

/// 只有驱动写入私有标记的真实客户端检索调用才能匹配到结果。
pub(super) fn calls(request: &Request) -> BTreeSet<CallId> {
    request
        .messages
        .iter()
        .filter_map(|msg| match msg {
            Message::Assistant { blocks } => Some(blocks),
            _ => None,
        })
        .flatten()
        .filter_map(|block| match block {
            Block::ToolCall(call) if search_id(call).is_some() => Some(call.call_id),
            _ => None,
        })
        .collect()
}

pub(super) fn call(call: &ToolCall, call_id: String) -> Option<Typed> {
    search_id(call)?;
    let arguments = serde_json::from_str(call.args.as_str()).ok()?;
    Some(Typed::ToolSearchCall {
        call_id,
        execution: "client",
        status: "completed",
        arguments,
    })
}

pub(super) fn output(call_id: String, blocks: &[Block], error: bool) -> Typed {
    let specs: Vec<ToolSpec> = match blocks {
        [Block::Text(text)] if !error => serde_json::from_str(&text.text).unwrap_or_default(),
        _ => Vec::new(),
    };
    Typed::ToolSearchOutput {
        call_id,
        execution: "client",
        status: "completed",
        tools: specs.into_iter().map(DeferredTool::new).collect(),
    }
}
