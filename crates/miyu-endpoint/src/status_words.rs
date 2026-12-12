//! 运行状态行的词（施工 RW-1，`internal/blueprint/status-words.md`）：回答时输入框上面那一行轮换的词由核心合好交给头，终端、
//! 网页不再各存一份。
//!
//! - 词全来自词包：开着的包的 `[status_words]`（出厂的那一个 `status-words` 也是一个能停用的包），照先后接起来，最后接自定义词
//!   `ui.status_words`（[`merge`]）。都没有的档是空的，头这时不写词，只画点、用时、重试。
//! - 节奏（一个词至少停多久、安静多久算一阵完、没事件时多久换）和档的秒数是核心的资源 `resources/core/status-line.json`
//!   （[`Rhythm`]），词包只给词。
//! - `status.words {language?}`（[`get`]）照这个连接的语言交；推送 `status.words.changed` 由配置的订阅推（`subscriptions/config.rs`），
//!   照同一个 [`of`] 算，变了才推。
//! - 旧的 `web.status_words*`、`tui.status_words*` 起来时并进来（[`moved`]）。

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_store::packages::Layer;

use crate::Core;
use crate::config::Config;
use crate::hello::Peer;
use crate::refusal::Refusal;
use crate::settings::UiSettings;

mod merge;
pub(crate) mod moved;
pub(crate) mod push;

const TARGET: &str = "miyu::endpoint";

/// 节奏在资源目录里的位置。
const RHYTHM: &str = "core/status-line.json";

/// 换词的节奏和档（`resources/core/status-line.json`）：范围都是 `[最小, 最大]` 毫秒，头每换上一个词在里面随机定一次。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rhythm {
    /// 一个词至少停多久：一阵事件完了，没停够也要等停够再换。
    dwell_ms: [u64; 2],
    /// 最后一件事之后安静多久，这一阵才算完。
    quiet_ms: u64,
    /// 没有事件时，一个词待多久换。
    idle_ms: [u64; 2],
    /// 各档从这一轮跑了几秒起，从小到大。
    tiers: Vec<u64>,
}

impl Rhythm {
    /// 读资源目录 `resources` 里的节奏。
    ///
    /// # Errors
    ///
    /// 读不出来、读不懂、档不是从小到大不重复的（安装坏了）。
    pub(crate) fn load(resources: &Path) -> Result<Rhythm, String> {
        let path = resources.join(RHYTHM);
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{RHYTHM}: {error}"))?;
        let rhythm: Rhythm =
            serde_json::from_str(&text).map_err(|error| format!("{RHYTHM}: {error}"))?;
        if rhythm.tiers.is_empty() || !rhythm.tiers.windows(2).all(|pair| pair[0] < pair[1]) {
            return Err(format!("{RHYTHM}: tiers must rise, at least one"));
        }
        Ok(rhythm)
    }
}

/// `status.words` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Params {
    /// 要哪种语言：2 到 8 个小写字母。不写照这个连接的语言。
    #[serde(default)]
    language: Option<String>,
}

/// `status.words`：照 `language`（不写照连接的语言）合好的词和节奏。
///
/// # Errors
///
/// 语言的写法不对（`bad_params`）；节奏的资源读不出来（`internal`，记一行 `WARN`）。
pub(crate) fn get(core: &Core, peer: Peer, params: Params) -> Result<Value, Refusal> {
    let language = params.language.unwrap_or_else(|| peer.language.to_string());
    if !crate::human::is_language_code(&language) {
        return Err(Refusal::BAD_PARAMS);
    }
    let config = core.config_now().borrow().clone();
    of(core, &config, &language).map_err(|error| {
        tracing::warn!(target: TARGET, error = %error, "status words unreadable");
        Refusal::INTERNAL
    })
}

/// 照配置 `config`、这时开着的包，合好 `language` 这一种的词：`status.words` 的回应、`status.words.changed` 的 `params`。
///
/// # Errors
///
/// 节奏的资源读不出来。
pub(crate) fn of(core: &Core, config: &Config, language: &str) -> Result<Value, String> {
    let rhythm = Rhythm::load(core.resources.path())?;
    let custom = UiSettings::from(&config.resolved().values())
        .status_words
        .unwrap_or_default();
    let visible = core.packages_of();
    let mut packs: Vec<(bool, &str, &miyu_config::package::StatusWords)> = visible
        .iter()
        .filter_map(|found| {
            let words = found.read.as_ref().ok()?.status_words.as_ref()?;
            Some((found.layer != Layer::Shipped, found.id.as_str(), words))
        })
        .collect();
    // 出厂的在前，别的照编号：先后定死，推送才比得出变没变。
    packs.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let packs: Vec<_> = packs.into_iter().map(|(_, _, words)| words).collect();
    let tiers: Vec<Value> = merge::merge(&rhythm.tiers, &packs, &custom, language)
        .into_iter()
        .map(|tier| json!({"after": tier.after, "words": tier.words}))
        .collect();
    Ok(json!({
        "language": language,
        "dwell_ms": rhythm.dwell_ms,
        "quiet_ms": rhythm.quiet_ms,
        "idle_ms": rhythm.idle_ms,
        "tiers": tiers,
    }))
}

#[cfg(test)]
mod tests;
