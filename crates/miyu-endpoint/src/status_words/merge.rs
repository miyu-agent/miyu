//! 合词（施工 RW-1，`internal/blueprint/status-words.md`「合起来」）：开着的词包照先后、再接自定义词，每一档各合一串。纯的：
//! 节奏、包、自定义词都从外面给。
//!
//! - 档照节奏里的秒数（`tiers`，从小到大）。包里每一档都加的（`every`）加到每一档；只加到一档的（`[[status_words.tiers]]`）
//!   加到「这一秒时用的那一档」：`after` 不超过它的最后一档，比第一档还小的算第一档。出厂有这一档的就是这一档。
//! - 一个包里先接每一档都加的、再接只加到这一档的；包和包照交进来的先后；最后接自定义词（两头的空白去掉，空的不算）。
//! - 只挑 `language` 这一种语言写的词，不退回别的语言：词包的词就是这种语言的内容，混进别的语言不对。自定义词不分语言。
//! - 一档里重复的只留第一次出现的那个。都没有的档是空的：头这时不写词。

use std::collections::HashSet;

use miyu_config::package::StatusWords;

/// 合好的一档：`after` 秒以后用这些词。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tier {
    /// 这一轮跑了几秒以后用这一档。
    pub(crate) after: u64,
    /// 这一档的词，照先后、去了重。
    pub(crate) words: Vec<String>,
}

/// 照档的秒数 `tiers`（从小到大）合：`packs` 是开着的词包照先后，`custom` 是自定义词。
pub(crate) fn merge(
    tiers: &[u64],
    packs: &[&StatusWords],
    custom: &[String],
    language: &str,
) -> Vec<Tier> {
    let mut merged: Vec<Tier> = tiers
        .iter()
        .map(|after| Tier {
            after: *after,
            words: Vec::new(),
        })
        .collect();
    for pack in packs {
        let every = pack.every.get(language);
        for (at, tier) in merged.iter_mut().enumerate() {
            tier.words.extend(every.into_iter().flatten().cloned());
            let own = pack
                .tiers
                .iter()
                .filter(|one| place(tiers, one.after) == Some(at))
                .filter_map(|one| one.words.get(language));
            tier.words.extend(own.flatten().cloned());
        }
    }
    let custom: Vec<&str> = custom
        .iter()
        .map(|word| word.trim())
        .filter(|word| !word.is_empty())
        .collect();
    for tier in &mut merged {
        tier.words
            .extend(custom.iter().map(|word| (*word).to_string()));
        let mut seen = HashSet::new();
        tier.words.retain(|word| seen.insert(word.clone()));
    }
    merged
}

/// `after` 秒时用的是第几档：`after` 不超过它的最后一档；比第一档还小的是第一档；一档都没有的没有。
fn place(tiers: &[u64], after: u64) -> Option<usize> {
    if tiers.is_empty() {
        return None;
    }
    Some(tiers.iter().rposition(|start| *start <= after).unwrap_or(0))
}

#[cfg(test)]
mod tests;
