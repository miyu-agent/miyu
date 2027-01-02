//! 线上的写法：Responses 接口 `input` 里的一项项、工具面（`internal/blueprint/drivers/openai-responses.md`「怎么走：编码」）。
//!
//! 全用结构体，字段照声明的先后写出去，不经过 `serde_json::Value` 的映射。参数格式原样照抄。

use miyu_kernel::block::Block;
use miyu_kernel::raw::RawJson;
use miyu_kernel::request::{Message, Request, ToolSpec};
use miyu_kernel::tool::{PLUGIN_DESCRIBE, PLUGIN_INVOKE, PLUGIN_SEARCH};
use serde::Serialize;

use crate::Fragments;
use crate::fragments::{Builder, Inline};

/// `input` 里的一项：带角色的消息，或者带种类的一项。
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(super) enum Item {
    /// `{"role":…,"content":…}`。
    Role(RoleMessage),
    /// `{"type":…,…}`。
    Typed(Typed),
}

/// 带角色的消息。
#[derive(Debug, Serialize)]
pub(super) struct RoleMessage {
    /// `user` 或者 `assistant`。
    pub(super) role: &'static str,
    /// 全是文字的是一个字符串，有图片、文件的分成几段。
    pub(super) content: Content,
}

/// 带种类的一项。
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Typed {
    /// 带 `phase` 的 assistant 正文（施工 ME-2，[`super::phase`]）：写成完整的一项，`phase` 原样。
    Message {
        /// 总是 `assistant`。
        role: &'static str,
        /// 解码时存下的原样。
        phase: String,
        /// 只有一段字。
        content: [OutputText; 1],
    },
    /// 回传的思考：`id`、摘要、加密的内容。
    Reasoning {
        /// 这一项的编号。
        id: String,
        /// 摘要；字是空的写 `[]`。
        summary: Vec<Summary>,
        /// 加密的思考，原样。
        encrypted_content: String,
    },
    /// 一次工具调用，不写 `id`（服务端没存，写了会去找）。
    FunctionCall {
        /// 调用的编号。
        call_id: String,
        /// 工具名。
        name: String,
        /// 参数原文：一个字符串。
        arguments: String,
        /// 检索后模型能附工具所在的命名空间。
        #[serde(skip_serializing_if = "Option::is_none")]
        namespace: Option<String>,
    },
    /// 客户端检索的历史调用，参数是 JSON 对象。
    ToolSearchCall {
        call_id: String,
        execution: &'static str,
        status: &'static str,
        arguments: serde_json::Map<String, serde_json::Value>,
    },
    /// 客户端检索的历史结果。调用编号照原调用，声明照历史。
    ToolSearchOutput {
        call_id: String,
        execution: &'static str,
        status: &'static str,
        tools: Vec<DeferredTool>,
    },
    /// 一次调用的结果。
    FunctionCallOutput {
        /// 对应的那次调用的编号。
        call_id: String,
        /// 全是文字的是一个字符串，有图片、文件的分成几段。
        output: Content,
    },
}

/// 一段摘要。
#[derive(Debug, Serialize)]
pub(super) struct Summary {
    /// 总是 `summary_text`。
    #[serde(rename = "type")]
    pub(super) kind: &'static str,
    /// 字。
    pub(super) text: String,
}

/// assistant 说的一段字：`{"type":"output_text","text":…}`。
#[derive(Debug, Serialize)]
pub(super) struct OutputText {
    /// 总是 `output_text`。
    #[serde(rename = "type")]
    pub(super) kind: &'static str,
    /// 字。
    pub(super) text: String,
}

/// 消息、结果的内容。
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(super) enum Content {
    /// 全是文字。
    Text(String),
    /// 分成几段。
    Parts(Vec<Part>),
}

/// 分段的内容里的一段：线上的种类是 `input_text`、`input_image`、`input_file`。
#[derive(Debug, Serialize)]
#[serde(tag = "type")]
pub(super) enum Part {
    /// 字。
    #[serde(rename = "input_text")]
    Text {
        /// 字。
        text: String,
    },
    /// 图片，写成 data URL。
    #[serde(rename = "input_image")]
    Image {
        /// `data:…;base64,…`：base64 发的时候才编（施工 V-38）。
        image_url: Inline,
    },
    /// 文件（PDF），写成 data URL。
    #[serde(rename = "input_file")]
    File {
        /// 文件名。
        filename: String,
        /// `data:…;base64,…`：base64 发的时候才编（施工 V-38）。
        file_data: Inline,
    },
}

/// 工具面上的一件工具。
#[derive(Debug, Serialize)]
pub(super) struct Tool<'a> {
    /// 总是 `function`。
    #[serde(rename = "type")]
    kind: &'static str,
    name: &'a str,
    description: &'a str,
    /// 参数格式原样照抄。
    parameters: &'a RawJson,
    /// 一定写假的：这一家默认严格，严格模式要每个参数都必填（图纸「起草时定的」第 3 条）。
    strict: bool,
}

/// 客户端检索结果里的函数。
#[derive(Debug, Serialize)]
pub(super) struct DeferredTool {
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    spec: ToolSpec,
    strict: bool,
    defer_loading: bool,
}

impl DeferredTool {
    pub(super) fn new(spec: ToolSpec) -> Self {
        Self {
            kind: "function",
            spec,
            strict: false,
            defer_loading: true,
        }
    }
}

/// 工具面上的原生客户端检索声明。
#[derive(Serialize)]
struct SearchTool<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    execution: &'static str,
    description: &'a str,
    parameters: &'a RawJson,
}

/// 供应商那边的一件工具声明（设计 72，施工 DSR-3）：只有种类，`{"type":<名字>}`。
#[derive(Debug, Serialize)]
struct HostedTool<'a> {
    /// 声明的名字，例如 `deepseek_web_search`。
    #[serde(rename = "type")]
    kind: &'a str,
}

/// 函数工具那一截：照统一的请求的先后，没有工具的是空的。
pub(super) fn tools(request: &Request, native: bool) -> Vec<Tool<'_>> {
    request
        .tools
        .iter()
        .filter(|tool| {
            !native
                || !matches!(
                    tool.name.as_str(),
                    PLUGIN_DESCRIBE | PLUGIN_INVOKE | PLUGIN_SEARCH
                )
        })
        .map(|tool| Tool {
            kind: "function",
            name: &tool.name,
            description: &tool.description,
            parameters: &tool.parameters,
            strict: false,
        })
        .collect()
}

/// 发不发工具面：有工具、历史里有工具调用，或者这一次要接供应商那边的工具声明（`hosted` 不是空的）。都没有的不发；
/// 历史里有调用的，没有工具也发一个空的。
pub(super) fn listed(request: &Request, call: &crate::Call) -> bool {
    !request.tools.is_empty()
        || calls_tools(request)
        || !call.hosted.is_empty()
        || call.discovery.is_some()
}

/// 写 `,"tools":` 和工具面：`functions` 是函数工具那一截编好的 `[…]`（整份编码当场编，留着的历史用留着的那一份），`hosted`
/// 接在它后面。`hosted` 是空的只写 `functions`，字节和以前一样；不是空的去掉 `functions` 收尾的 `]`，一件一件接上
/// `{"type":<名字>}` 再收尾。供应商那边的这一截每次照这一次的 `hosted` 写、不留着：前后两次的 `hosted` 不一样时不会用上旧的。
pub(super) fn write_tools(
    body: &mut Builder,
    functions: &Fragments,
    any_function: bool,
    call: &crate::Call,
) {
    body.extend_from_slice(b",\"tools\":");
    body.append(functions);
    if call.hosted.is_empty() && call.discovery.is_none() {
        return;
    }
    // 工具面里没有图片、文件，`[…]` 的最后一个字节一定是字 `]`。
    body.pop();
    if let Some(discovery) = &call.discovery {
        if any_function {
            body.push(b',');
        }
        body.json(&SearchTool {
            kind: "tool_search",
            execution: "client",
            description: &discovery.entry.description,
            parameters: &discovery.entry.parameters,
        });
    }
    for (index, name) in call.hosted.iter().enumerate() {
        if any_function || call.discovery.is_some() || index > 0 {
            body.push(b',');
        }
        body.json(&HostedTool { kind: name });
    }
    body.push(b']');
}

/// 历史里有没有工具调用。
fn calls_tools(request: &Request) -> bool {
    request.messages.iter().any(|message| match message {
        Message::Assistant { blocks } => blocks
            .iter()
            .any(|block| matches!(block, Block::ToolCall(_))),
        Message::User { .. } | Message::Tool { .. } => false,
    })
}
