//! 思考强度怎么写（`internal/blueprint/drivers/openai-responses.md`「思考强度」，`models.md`「驱动要守的约定」第 13 条）：接在请求
//! 的最后。
//!
//! - 没有：照供应商的默认，不发 `reasoning`、看不到摘要（图纸「起草时定的」第 12 条）；会思考的模型（`Call.thinks`，施工 ME-2）
//!   只要加密的思考 `"include":["reasoning.encrypted_content"]`，好原样回传（`store` 是假的，服务端不存）。
//! - 档位：`"reasoning":{"effort":"<档位>","summary":"auto"}`，`"include":["reasoning.encrypted_content"]`：要摘要给人看，要
//!   加密的思考好原样回传。
//! - `off`（目录写 `none` 的那一档）：`"reasoning":{"effort":"none"}`。
//! - `on`：这一家没有开关，不会有；来了照没有算。

use crate::fragments::Builder;
use crate::{EFFORT_OFF, EFFORT_ON};

/// 要加密的思考。
const INCLUDE: &[u8] = br#","include":["reasoning.encrypted_content"]"#;

/// 照这一次的思考强度 `effort`、模型会不会思考 `thinks`，接在 `body` 后面（不含收尾的 `}`）。
pub(super) fn write(body: &mut Builder, effort: Option<&str>, thinks: bool) {
    match effort {
        None | Some(EFFORT_ON) if thinks => body.extend_from_slice(INCLUDE),
        None | Some(EFFORT_ON) => {}
        Some(EFFORT_OFF) => body.extend_from_slice(br#","reasoning":{"effort":"none"}"#),
        Some(level) => {
            body.extend_from_slice(br#","reasoning":{"effort":"#);
            body.json(level);
            body.extend_from_slice(br#","summary":"auto"}"#);
            body.extend_from_slice(INCLUDE);
        }
    }
}
