//! 并进旧的自定义词（施工 RW-1，`internal/blueprint/status-words.md`「以前的两个头各自的那几项」）：终端、网页以前各有一份
//! `tui.status_words`、`web.status_words`（自定义词）和 `*_only`（只用自定义词），现在只有核心的 `ui.status_words`。核心起来时
//! 看一眼系统配置：
//!
//! 1. 写着旧键的，旧的词照先后接在 `ui.status_words` 已有的后面（去掉两头空白、空的不算、重复的只留第一个），旧键全删掉；
//! 1. 写着旧键的，合法旧词照先后接在 `ui.status_words` 已有的后面（去掉两头空白、空的不算、重复的只留第一个），删掉合法的旧词键；
//!    走 `config.set` 那一条路（`config::forget::edit_system`）。类型不对的旧值不导入、原样留着不删，打一行不含用户内容的告警。
//! 2. 以前开着「只用自定义词」、并完又有词的，停用出厂词包：效果和以前一样。合法的「只用自定义词」旧键留到停包真的生效后再删，
//!    这样停包失败或进程中途退出时，下次启动能续上并收敛；没有词的不停，旧键当场删掉。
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
    /// 改好的字；需要停用出厂词包时，合法的「只用自定义词」旧键留到停包生效后再由 [`clear_only`] 删。
    pub(crate) text: String,
    /// 要停用出厂词包：以前开着「只用自定义词」，并完有词。
    pub(crate) stop_shipped: bool,
    /// 类型不对的旧键（照 `plan` 的先后）：不导入、原样留着不删，由调用方打不含用户内容的告警。
    pub(crate) wrong_type: Vec<String>,
}

/// 照 `plan` 并一份系统配置的字 `text`；一个旧键都没写的（或者读不懂、放不进去的）交回空的，不动。
pub(crate) fn moved(text: &str, plan: &Plan) -> Option<Moved> {
    let document: DocumentMut = text.parse().ok()?;
    let written = |key: &str| lookup(&document, key);
    let has_old = plan
        .words
        .iter()
        .chain(&plan.only)
        .any(|key| written(key).is_some());
    if !has_old {
        return None;
    }
    let mut wrong_type: Vec<String> = Vec::new();
    let mut valid_words_keys: Vec<&String> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let into_ok = match written(INTO) {
        None => true,
        Some(item) => match as_word_list(item) {
            Some(existing) => {
                push_words(&mut words, existing);
                true
            }
            None => false,
        },
    };
    let existing_len = words.len();
    for key in &plan.words {
        let Some(item) = written(key) else {
            continue;
        };
        match as_word_list(item) {
            Some(listed) => {
                if into_ok {
                    push_words(&mut words, listed);
                    valid_words_keys.push(key);
                }
            }
            None => wrong_type.push(key.clone()),
        }
    }
    let mut valid_only_keys: Vec<&String> = Vec::new();
    let mut only = false;
    for key in &plan.only {
        let Some(item) = written(key) else {
            continue;
        };
        match item.as_bool() {
            Some(flag) => {
                only |= flag;
                valid_only_keys.push(key);
            }
            None => wrong_type.push(key.clone()),
        }
    }
    let stop_shipped = only && !words.is_empty();
    let mut text = text.to_string();
    if words.len() > existing_len {
        let list: Vec<Value> = words
            .iter()
            .map(|word| Value::Text(Cow::Owned(word.clone())))
            .collect();
        let value = Value::List(Cow::Owned(list));
        text = edit::apply(&text, Change::Set(INTO, &value)).ok()?;
    }
    for key in valid_words_keys {
        text = edit::apply(&text, Change::Unset(key)).ok()?;
    }
    if !stop_shipped {
        for key in valid_only_keys {
            text = edit::apply(&text, Change::Unset(key)).ok()?;
        }
    }
    Some(Moved {
        text,
        stop_shipped,
        wrong_type,
    })
}

/// 停用出厂词包生效后，删掉合法的「只用自定义词」旧键；类型不对的原样留着。
pub(crate) fn clear_only(text: &str, plan: &Plan) -> String {
    let Ok(document) = text.parse::<DocumentMut>() else {
        return text.to_string();
    };
    let valid: Vec<&String> = plan
        .only
        .iter()
        .filter(|key| lookup(&document, key).and_then(Item::as_bool).is_some())
        .collect();
    let mut out = text.to_string();
    for key in valid {
        if let Ok(next) = edit::apply(&out, Change::Unset(key)) {
            out = next;
        }
    }
    out
}

/// 数组且每一项都是字符串；别的类型（含混入非字符串的数组）交回空的。
fn as_word_list(item: &Item) -> Option<Vec<&str>> {
    let array = item.as_array()?;
    let mut words = Vec::with_capacity(array.len());
    for value in array {
        words.push(value.as_str()?);
    }
    Some(words)
}

/// 去掉两头空白、空的不算、重复的只留第一个。
fn push_words<'a>(into: &mut Vec<String>, items: impl IntoIterator<Item = &'a str>) {
    for word in items.into_iter().map(str::trim) {
        if !word.is_empty() && !into.iter().any(|seen| seen == word) {
            into.push(word.to_string());
        }
    }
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
        let mut changed = false;
        let mut wrong_type: Vec<String> = Vec::new();
        let written = crate::config::forget::edit_system(self, |text| {
            stop = false;
            changed = false;
            wrong_type.clear();
            match moved(text, &plan) {
                Some(moved) => {
                    stop = moved.stop_shipped;
                    changed = moved.text != text;
                    wrong_type = moved.wrong_type;
                    moved.text
                }
                None => text.to_string(),
            }
        });
        for key in &wrong_type {
            tracing::warn!(
                target: TARGET,
                key = key.as_str(),
                "old status words key has wrong type"
            );
        }
        if !stop || (changed && !written) {
            return;
        }
        if let Err(refusal) = crate::extensions::set_on(self, &plan.shipped, false).await {
            tracing::warn!(target: TARGET, refusal = ?refusal, "shipped status words not switched off");
            return;
        }
        self.follow_switches().await;
        crate::config::forget::edit_system(self, |text| clear_only(text, &plan));
    }
}

#[cfg(test)]
mod tests;
