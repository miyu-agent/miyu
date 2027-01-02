//! 按原名执行的只读工具出错后，提示按引用再查（设计 25 W13，施工 LL-8）。
//! 只补一块文字。检索结果、权限和工具的原始错误都不动。

use serde_json::{Map, Value};

use crate::block::{Block, Text};
use crate::event::{Body, ToolStatus};
use crate::history::History;
use crate::id::TurnId;
use crate::origin::By;
use crate::session::Policy;
use crate::session::step::Pending;
use crate::tool::{Access, brief_argument};

/// 只解析小对象，避免为查引用在出错路径上重读大段文件。
const OBJECT_BYTES: usize = 16_384;

pub(in crate::session) fn rediscover(
    policy: &Policy,
    history: &History,
    turn: TurnId,
    call: &Pending,
) -> Block {
    let mut text = include_str!("../../../../../resources/core/plugin-rediscover.txt")
        .trim_end()
        .to_owned();
    if let Some(name) = candidate(policy, history, turn, call) {
        text.push('\n');
        text.push_str(&serde_json::json!({"query":name}).to_string());
    }
    Block::Text(Text::new(text))
}

fn candidate<'a>(
    policy: &'a Policy,
    history: &History,
    turn: TurnId,
    call: &Pending,
) -> Option<&'a str> {
    let prior = history.events().iter().rev().find_map(|event| {
        if event.turn == Some(turn)
            && event.seq < call.id.message()
            && let By::Tool(tool) = &event.by
            && let Body::ToolResult(result) = &event.body
            && result.call_id == tool.call_id
            && result.status == ToolStatus::Ok
        {
            return Some(result);
        }
        None
    })?;
    let [Block::Text(text)] = prior.blocks.as_slice() else {
        return None;
    };
    let fields = object(&text.text)?;
    let args = object(&call.args)?;
    // 只用原值做相等比较。交给模型的是当前目录里的名字，不拼接工具给的文字。
    let mut keys = fields.iter().filter(|(key, value)| {
        brief_argument(key)
            && value.as_str().is_some_and(|s| !s.is_empty())
            && args.values().any(|arg| arg == *value)
    });
    let (key, _) = keys.next()?;
    if keys.next().is_some() {
        return None;
    }
    let mut names = policy.deferred.keys().filter(|name| {
        **name != call.name
            && name
                .strip_suffix(key)
                .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('_'))
            && policy
                .tools
                .get(*name)
                .is_some_and(|rule| !rule.command_only && rule.access == Access::Read)
    });
    let name = names.next()?;
    names.next().is_none().then_some(name)
}

fn object(text: &str) -> Option<Map<String, Value>> {
    if text.len() > OBJECT_BYTES {
        return None;
    }
    serde_json::from_str(text).ok()
}
