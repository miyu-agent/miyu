//! 照这一次请求填的另配的头（施工 PH-3，`internal/blueprint/models.md`「怎么走」第一条第 4 条）：挑候选时换好种子、取好
//! 密钥（`choice.rs`），用到 `{model}`、`{context_window}`、`{max_output}` 的留到真发的那一刻（`exchange.rs`），照这一次
//! 真发的模型名、这个模型的窗口、这一次的输出上限填。哪一格没有值的整条不发。

use std::borrow::Cow;

use miyu_drivers::Call;
use miyu_http::Endpoint;
use miyu_models::headers::{Filled, Sent};

/// 等真发的那一刻才填的头，和填它们要的、挑定模型时就知道的两样。
pub(super) struct Waiting {
    /// 用到这一次请求的值的头，照名字排（`miyu_models::provider::Headers::waiting`）。
    headers: Vec<(String, Filled)>,
    /// 这个模型的上下文窗口（模型资料，和这一轮的限额同一个来源）：不知道的没有。
    window: Option<u64>,
    /// 模型资料里的最大输出：这一次没写输出上限（照供应商的默认）时照它。不知道的没有。
    max_output: Option<u64>,
}

impl Waiting {
    /// `headers` 是挑候选时留下的，`window`、`max_output` 照真发的那个模型的资料。
    pub(super) fn new(
        headers: Vec<(String, Filled)>,
        window: Option<u64>,
        max_output: Option<u64>,
    ) -> Waiting {
        Waiting {
            headers,
            window,
            max_output,
        }
    }

    /// 发 `call` 用的端点：`endpoint` 上接着挂填好的头。没有要等的头的照原样借出去，和以前一个字节不差。
    /// 最大输出照这一次真写进请求的（已经照窗口剩下的压过，`exchange::capped`），没写的照模型资料。
    pub(super) fn on<'a>(&self, endpoint: &'a Endpoint, call: &Call) -> Cow<'a, Endpoint> {
        if self.headers.is_empty() {
            return Cow::Borrowed(endpoint);
        }
        let sent = Sent {
            model: call.model.as_str(),
            context_window: self.window,
            max_output: call.max_output.map(u64::from).or(self.max_output),
        };
        let filled = self
            .headers
            .iter()
            .filter_map(|(name, value)| Some((name, value.finish(Some(&sent))?)));
        Cow::Owned(filled.fold(endpoint.clone(), |endpoint, (name, value)| {
            endpoint.with_header(name, value)
        }))
    }
}
