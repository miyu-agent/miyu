//! 并进旧的自定义词（施工 RW-1，`internal/blueprint/status-words.md`「以前的两个头各自的那几项」）：终端、网页以前各有一份
//! `tui.status_words`、`web.status_words`（自定义词）和 `*_only`（只用自定义词），现在只有核心的 `ui.status_words`。核心起来时
//! 看一眼系统配置：
//!
//! 1. 写着旧键的，旧的词照先后接在 `ui.status_words` 已有的后面（去掉两头空白、空的不算、重复的只留第一个），旧键全删掉；
//!    一次写盘，走 `config.set` 那一条路（`config::forget::edit_system`）。
//! 2. 以前开着「只用自定义词」、并完又有词的，停用出厂词包：效果和以前一样。没有词的不停：以前那样也是照旧用出厂词。
//!
//! 哪几个旧键、出厂词包叫什么是数据，在 `resources/core/status-line-moved.json`（[`Plan`]）。没有旧键的什么都不做，所以每次
//! 起来都看也不会动人的文件；写不进、资源读不出来的记一行，不拦起来。

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use toml_edit::{DocumentMut, Item};

use miyu_config::Value;
use miyu_config::edit::{self, Change};

use crate::Core;

const TARGET: &str = "miyu::endpoint";

/// 计划在资源目录里的位置。
const PLAN: &str = "core/status-line-moved.json";

/// 并进哪一项：核心自己的自定义词。
const INTO: &str = "ui.status_words";

/// 并哪几个旧键、停哪个包（`resources/core/status-line-moved.json`）。
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    /// 以前的自定义词，照这个先后接。
    words: Vec<String>,
    /// 以前的「只用自定义词」。
    only: Vec<String>,
    /// 出厂词包的编号。
    shipped: String,
}

impl Plan {
    /// 读资源目录 `resources` 里的计划。
    ///
    /// # Errors
    ///
    /// 读不出来、读不懂（安装坏了）。
    pub(crate) fn load(resources: &Path) -> Result<Plan, String> {
        let text = std::fs::read_to_string(resources.join(PLAN))
            .map_err(|error| format!("{PLAN}: {error}"))?;
        serde_json::from_str(&text).map_err(|error| format!("{PLAN}: {error}"))
    }
}

/// 并完的样子。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Moved {
    /// 改好的字。
    pub(crate) text: String,
    /// 要停用出厂词包：以前开着「只用自定义词」，并完有词。
    pub(crate) stop_shipped: bool,
}

/// 照 `plan` 并一份系统配置的字 `text`；一个旧键都没写的（或者读不懂、放不进去的）交回空的，不动。
pub(crate) fn moved(text: &str, plan: &Plan) -> Option<Moved> {
    let document: DocumentMut = text.parse().ok()?;
    let written = |key: &str| lookup(&document, key);
    let old: Vec<&String> = plan
        .words
        .iter()
        .chain(&plan.only)
        .filter(|key| written(key).is_some())
        .collect();
    if old.is_empty() {
        return None;
    }
    let mut words: Vec<String> = Vec::new();
    for key in std::iter::once(INTO).chain(plan.words.iter().map(String::as_str)) {
        let listed = written(key).and_then(Item::as_array).into_iter().flatten();
        for word in listed.filter_map(|value| value.as_str()).map(str::trim) {
            if !word.is_empty() && !words.iter().any(|seen| seen == word) {
                words.push(word.to_string());
            }
        }
    }
    let only = plan
        .only
        .iter()
        .any(|key| written(key).and_then(Item::as_bool) == Some(true));
    let mut text = text.to_string();
    if !words.is_empty() {
        let list: Vec<Value> = words
            .iter()
            .map(|word| Value::Text(Cow::Owned(word.clone())))
            .collect();
        let value = Value::List(Cow::Owned(list));
        text = edit::apply(&text, Change::Set(INTO, &value)).ok()?;
    }
    for key in old {
        text = edit::apply(&text, Change::Unset(key)).ok()?;
    }
    Some(Moved {
        text,
        stop_shipped: only && !words.is_empty(),
    })
}

/// 文档里点号分开的键 `key` 写着的那一格。
fn lookup<'a>(document: &'a DocumentMut, key: &str) -> Option<&'a Item> {
    let path = miyu_config::key::split(key)?;
    let (last, parents) = path.split_last()?;
    let mut table = document.as_table() as &dyn toml_edit::TableLike;
    for part in parents {
        table = table.get(part.as_str())?.as_table_like()?;
    }
    table.get(last.as_str())
}

impl Core {
    /// 起来时并进旧的自定义词（见模块的说明）：在拉起扩展、监视配置之前调一次。
    pub async fn move_status_words(self: &Arc<Self>) {
        let plan = match Plan::load(self.resources.path()) {
            Ok(plan) => plan,
            Err(error) => {
                tracing::warn!(target: TARGET, error = %error, "status words plan unreadable");
                return;
            }
        };
        let mut stop = false;
        let written = crate::config::forget::edit_system(self, |text| match moved(text, &plan) {
            Some(moved) => {
                stop = moved.stop_shipped;
                moved.text
            }
            None => text.to_string(),
        });
        if !written || !stop {
            return;
        }
        if let Err(refusal) = crate::extensions::set_on(self, &plan.shipped, false).await {
            tracing::warn!(target: TARGET, refusal = ?refusal, "shipped status words not switched off");
        }
        self.follow_switches().await;
    }
}

#[cfg(test)]
mod tests;
