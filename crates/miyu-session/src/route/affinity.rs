//! Responses 会话标识（施工 RCA-1 起头，RCA-2 改成默认带，`internal/blueprint/drivers/openai-responses.md`「缓存」）：会话的
//! 请求（主请求和旁路请求）真发给内置 `openai-responses` 驱动时，请求体带 `prompt_cache_key`，请求头带 `session-id`、
//! `thread-id`，三样同一个值，照参考客户端（Codex）的做法，没有开关。
//!
//! 值照路由的种子算（[`miyu_models::headers::responses_thread`]）：重启以后不变，分叉出来的照来源会话（施工 FC-1），上游认同
//! 一个标识才吃得到来源会话的缓存。不存文件，造路由时算好。一次性调用、`provider.test`、别的驱动都不走这里。

use std::sync::Arc;

use miyu_drivers::openai_responses::FAMILY;
use miyu_kernel::id::SessionId;
use miyu_models::provider::Provider;

use super::base::{Ready, Speaker};

/// 自动补的两个头，小写照参考客户端。
const HEADERS: [&str; 2] = ["session-id", "thread-id"];

/// 种子 `seed` 的会话标识：造路由时算一次，主请求、旁路请求共用。
pub(super) fn thread(seed: &SessionId) -> Arc<str> {
    Arc::from(miyu_models::headers::responses_thread(seed.as_str()))
}

/// 这一次真发给内置 Responses 驱动的，补上会话标识 `thread`。供应商（用户配置或档案）已经配了同名头的（不分大小写，连发送时
/// 才填的模板也算，施工 PH-3）不加也不盖；请求体的缓存键照旧是我们算的值，不把那个头的值抄进来（头里可能是令牌）。
pub(super) fn apply(thread: &Arc<str>, ready: &mut Ready, provider: &Provider) {
    if !matches!(&ready.speaker, Speaker::Builtin(driver) if driver.family() == FAMILY) {
        return;
    }
    for name in HEADERS {
        if !provider
            .headers
            .keys()
            .any(|key| key.eq_ignore_ascii_case(name))
        {
            ready
                .endpoint
                .headers
                .push((name.to_string(), thread.to_string()));
        }
    }
    ready.call.prompt_cache_key = Some(thread.to_string());
}
