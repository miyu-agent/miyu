//! assistant 正文的 `phase`（施工 ME-2，`internal/blueprint/drivers/openai-responses.md`「怎么走：解码」表里 `message` 那一行、
//! 「怎么走：编码」第 4 条）：模型在工具调用前说的话，`message` 项带 `"phase":"commentary"`，最终答复不带。Meta 和 OpenAI 的文档
//! 都说回放时要原样带回，丢了会降低质量，不带的被当成最终答复。
//!
//! 解码时照收到的原样存进这一块正文的私有数据 `{"phase":<值>}`，不只认 `commentary`（[`private`]）；编码时带着它的正文写成完整的
//! `message` 项（[`replayed`]）。

use miyu_kernel::block::{Private, Text};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::FAMILY;

/// 回传时落在工具调用后面要去掉的那一种（[`replayed`]）。
const COMMENTARY: &str = "commentary";

/// 存进私有数据的样子：`{"phase":<值>}`。
#[derive(Serialize)]
struct Written<'a> {
    phase: &'a str,
}

/// 读回来的样子：多出来的格不管。
#[derive(Deserialize)]
struct Read {
    phase: String,
}

/// `message` 项 `item` 带的 `phase` 写成这一块正文的私有数据；没有的、不是字符串的、空的没有。
pub(super) fn private(item: &Value) -> Option<Private> {
    let phase = item.get("phase").and_then(Value::as_str)?;
    (!phase.is_empty()).then(|| super::private(&Written { phase }))
}

/// 这块正文回传时写的 `phase`：私有数据是这个驱动的、里面有字符串 `phase` 的照原样，别的没有。`called` 是同一条回复里前面已经
/// 有工具调用：这时 `commentary` 不写，字留在原处。
///
/// 为什么去掉：工具调用的结果要等整条回复写完才接在后面，调用后面带 `commentary` 的正文 Muse 当成调用还在等结果时插了一段过渡语，
/// 整个请求报 400（opencode PR #65774 二分实测：去掉 `phase`、挪到第一个调用前面都是 200，`final_answer` 放在同一处也是 200，OpenAI
/// 收原样的）。
pub(super) fn replayed(said: &Text, called: bool) -> Option<String> {
    let private = said
        .private
        .as_ref()
        .filter(|private| private.driver.as_str() == FAMILY)?;
    let read: Read = serde_json::from_str(private.data.get()).ok()?;
    (!(called && read.phase == COMMENTARY)).then_some(read.phase)
}
