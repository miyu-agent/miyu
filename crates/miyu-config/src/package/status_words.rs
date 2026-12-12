//! 词包（施工 RW-1，`internal/blueprint/status-words.md`「词包」）：清单的 `[status_words]` 给运行状态行（回答时输入框上面
//! 轮换的那一行）带一批词，按语言写。直接写在表里的语言（`zh = [...]`）每一档都加；`[[status_words.tiers]]` 一张一档，`after`
//! 是这一轮跑了几秒以后用的那一档，只加到那一档。核心把启用着的包的词接在出厂词后面、人的自定义词前面（`status.words`）。
//!
//! 只认清单格式这一层：语言照 [`crate::phrases::LANGUAGES`]，每个词去掉前后空白不能是空的、最多 [`WORD_CHARS`] 个字，一串最多
//! [`LIST_WORDS`] 个，档最多 [`TIERS`] 张，一个词都没写的不收。哪一种包都能写（外观包除外），不参与认种类：只带它的是 `bundle`。

use std::collections::BTreeMap;

use toml_edit::{Item, TableLike};

use super::reader::Reader;
use super::{Code, Problem};
use crate::phrases::LANGUAGES;

/// 一个词最多几个字（照 Unicode 字符数），和自定义词 `ui.status_words` 一样。
pub const WORD_CHARS: usize = 40;

/// 一种语言的一串最多几个词。
pub const LIST_WORDS: usize = 100;

/// `[[status_words.tiers]]` 最多几张。
pub const TIERS: usize = 16;

/// 语言到这种语言的词，照写的先后。
pub type Lexicon = BTreeMap<String, Vec<String>>;

/// 一个包带的词。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusWords {
    /// 每一档都加的。
    pub every: Lexicon,
    /// 只加到某一档的，照写的先后。
    pub tiers: Vec<StatusTier>,
}

/// 只加到一档的词。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusTier {
    /// 这一轮跑了几秒以后：和出厂词库里 `after` 一样的那一档；出厂没有这一档的，加到这一秒时用的那一档。
    pub after: u64,
    /// 这一档加的词。
    pub words: Lexicon,
}

/// 读 `[status_words]`。表头在 `at`。
pub(super) fn read(
    reader: &Reader<'_>,
    table: &dyn TableLike,
    at: &Item,
) -> Result<StatusWords, Problem> {
    let keys: Vec<&str> = LANGUAGES.iter().copied().chain(["tiers"]).collect();
    reader.only(table, "status_words", &keys)?;
    let every = lexicon(reader, table, "status_words")?;
    let tiers = match table.get("tiers") {
        Some(node) => tiers(reader, node)?,
        None => Vec::new(),
    };
    let empty = every.is_empty() && tiers.iter().all(|tier| tier.words.is_empty());
    if empty {
        return Err(bad(
            reader,
            Some(at),
            "status_words",
            "[status_words] carries no words".to_string(),
        ));
    }
    Ok(StatusWords { every, tiers })
}

/// `[[status_words.tiers]]`：一张一档，`after` 必写。
fn tiers(reader: &Reader<'_>, node: &Item) -> Result<Vec<StatusTier>, Problem> {
    let Some(array) = node.as_array_of_tables() else {
        return Err(bad(
            reader,
            Some(node),
            "status_words.tiers",
            "status_words.tiers must be written as [[status_words.tiers]]".to_string(),
        ));
    };
    if array.len() > TIERS {
        return Err(bad(
            reader,
            Some(node),
            "status_words.tiers",
            format!("status_words.tiers has more than {TIERS} tiers"),
        ));
    }
    let keys: Vec<&str> = LANGUAGES.iter().copied().chain(["after"]).collect();
    let mut found: Vec<StatusTier> = Vec::new();
    for table in array {
        let name = "status_words.tiers";
        reader.only(table, name, &keys)?;
        let after = match table.get("after") {
            Some(item) => item
                .as_integer()
                .and_then(|after| u64::try_from(after).ok())
                .ok_or_else(|| {
                    bad(
                        reader,
                        Some(item),
                        "status_words.tiers.after",
                        "status_words.tiers.after must be a whole number of seconds, 0 or more"
                            .to_string(),
                    )
                })?,
            None => {
                return Err(reader.problem(
                    None,
                    Code::MissingKey,
                    "status_words.tiers.after",
                    "status_words.tiers.after is missing".to_string(),
                ));
            }
        };
        if found.iter().any(|tier| tier.after == after) {
            return Err(bad(
                reader,
                table.get("after"),
                "status_words.tiers.after",
                format!("status_words.tiers has two tiers with after = {after}"),
            ));
        }
        let words = lexicon(reader, table, name)?;
        found.push(StatusTier { after, words });
    }
    Ok(found)
}

/// 一张表里按语言写的几串词：没写的语言没有；写了的每个词去掉前后空白，空的、太长的、太多的不收。
fn lexicon(reader: &Reader<'_>, table: &dyn TableLike, name: &str) -> Result<Lexicon, Problem> {
    let mut found = Lexicon::new();
    for language in LANGUAGES {
        let Some(item) = table.get(language) else {
            continue;
        };
        let key = format!("{name}.{language}");
        let words = reader.texts(table, name, language)?;
        if words.len() > LIST_WORDS {
            return Err(bad(
                reader,
                Some(item),
                &key,
                format!("{key} has more than {LIST_WORDS} words"),
            ));
        }
        let mut list = Vec::with_capacity(words.len());
        for word in words {
            let word = word.trim();
            if word.is_empty() || word.chars().count() > WORD_CHARS {
                return Err(bad(
                    reader,
                    Some(item),
                    &key,
                    format!("{key}: each word is 1 to {WORD_CHARS} characters"),
                ));
            }
            list.push(word.to_string());
        }
        if !list.is_empty() {
            found.insert(language.to_string(), list);
        }
    }
    Ok(found)
}

fn bad(reader: &Reader<'_>, at: Option<&Item>, detail: &str, message: String) -> Problem {
    reader.problem(at, Code::BadStatusWords, detail, message)
}

#[cfg(test)]
mod tests;
