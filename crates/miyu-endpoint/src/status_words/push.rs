//! `status.words.changed`（施工 RW-1，`internal/blueprint/status-words.md`「推送」）：订阅着配置的连接，照它这一刻的语言记着
//! 上一次的词；配置变了、装卸或开关了包，再算一次，和上一次不一样才推一行，`params` 同 `status.words` 的回应。
//!
//! 配置的订阅（`subscriptions/config.rs`）在推完 `config.changed` 以后、收到「哪个包变了」时问它。换了界面语言也是配置变了：
//! 照新的语言算出来的不一样，照样推。

use serde_json::{Value, json};

use crate::Core;
use crate::config::Config;
use crate::hello::language_of;

/// 一个连接上一次的词：算不出来的（节奏的资源坏了）是没有，算出来了就推。
#[derive(Debug, Default)]
pub(crate) struct Pushed {
    last: Option<Value>,
}

impl Pushed {
    /// 订阅那一刻的词：照配置 `config` 和这个连接认的系统语言 `system`。
    pub(crate) fn start(core: &Core, config: &Config, system: &'static str) -> Pushed {
        Pushed {
            last: super::of(core, config, language_of(config, system)).ok(),
        }
    }

    /// 照这时的配置 `config` 再算一次：变了交回要推的那一行，没变的、算不出来的没有。
    pub(crate) fn next(
        &mut self,
        core: &Core,
        config: &Config,
        system: &'static str,
    ) -> Option<String> {
        let now = super::of(core, config, language_of(config, system)).ok()?;
        if self.last.as_ref() == Some(&now) {
            return None;
        }
        let line = json!({"jsonrpc": "2.0", "method": "status.words.changed", "params": &now});
        self.last = Some(now);
        Some(line.to_string())
    }
}
