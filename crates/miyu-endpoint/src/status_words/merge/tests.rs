//! 合词的规矩（`status_words/merge.rs`）：先后、去重、只挑这种语言、只加到一档的放哪一档、自定义词、都没有时是空的。

use std::collections::BTreeMap;

use miyu_config::package::{StatusTier, StatusWords};

use super::{Tier, merge};

/// 一种语言一串词。
fn words(pairs: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    pairs
        .iter()
        .map(|(language, list)| {
            (
                (*language).to_string(),
                list.iter().map(|word| (*word).to_string()).collect(),
            )
        })
        .collect()
}

/// 一种语言和它的几个词。
type Pairs<'a> = &'a [(&'a str, &'a [&'a str])];

/// 只带分档的词的包。
fn tiered(tiers: &[(u64, Pairs<'_>)]) -> StatusWords {
    StatusWords {
        every: BTreeMap::new(),
        tiers: tiers
            .iter()
            .map(|(after, pairs)| StatusTier {
                after: *after,
                words: words(pairs),
            })
            .collect(),
    }
}

fn tier(after: u64, list: &[&str]) -> Tier {
    Tier {
        after,
        words: list.iter().map(|word| (*word).to_string()).collect(),
    }
}

const TIERS: [u64; 3] = [0, 30, 90];

#[test]
fn packs_in_order_then_custom_words_per_tier() {
    let shipped = tiered(&[
        (0, &[("zh", &["思考中", "斟酌中"]), ("en", &["Thinking"])]),
        (30, &[("zh", &["抽丝剥茧"])]),
        (90, &[("zh", &["深思熟虑"])]),
    ]);
    let pack = StatusWords {
        every: words(&[("zh", &["喵"])]),
        tiers: vec![StatusTier {
            after: 30,
            words: words(&[("zh", &["还在想"])]),
        }],
    };
    let custom = ["  自一 ".to_string(), String::new(), "自二".to_string()];
    assert_eq!(
        merge(&TIERS, &[&shipped, &pack], &custom, "zh"),
        [
            tier(0, &["思考中", "斟酌中", "喵", "自一", "自二"]),
            tier(30, &["抽丝剥茧", "喵", "还在想", "自一", "自二"]),
            tier(90, &["深思熟虑", "喵", "自一", "自二"]),
        ]
    );
}

#[test]
fn only_the_asked_language_is_picked() {
    let shipped = tiered(&[(0, &[("zh", &["思考中"]), ("en", &["Thinking"])])]);
    let zh_only = StatusWords {
        every: words(&[("zh", &["喵"])]),
        tiers: Vec::new(),
    };
    assert_eq!(
        merge(&TIERS, &[&shipped, &zh_only], &[], "en"),
        [tier(0, &["Thinking"]), tier(30, &[]), tier(90, &[])]
    );
    // 别的语言（这台核心没有的也行）：只有自定义词。
    assert_eq!(
        merge(&[0], &[&shipped], &["Hi".to_string()], "fr"),
        [tier(0, &["Hi"])]
    );
}

#[test]
fn a_tier_the_rhythm_lacks_joins_the_tier_in_effect_at_that_second() {
    let pack = tiered(&[
        (10, &[("zh", &["十秒"])]),
        (45, &[("zh", &["四十五秒"])]),
        (600, &[("zh", &["十分钟"])]),
    ]);
    assert_eq!(
        merge(&TIERS, &[&pack], &[], "zh"),
        [
            tier(0, &["十秒"]),
            tier(30, &["四十五秒"]),
            tier(90, &["十分钟"])
        ]
    );
    // 节奏的第一档不从 0 起：更早的算第一档。
    assert_eq!(merge(&[5, 30], &[&pack], &[], "zh")[0], tier(5, &["十秒"]));
}

#[test]
fn repeats_keep_the_first_one() {
    let a = tiered(&[(0, &[("zh", &["思考中", "思考中"])])]);
    let b = StatusWords {
        every: words(&[("zh", &["思考中", "喵"])]),
        tiers: Vec::new(),
    };
    assert_eq!(
        merge(&[0], &[&a, &b], &["喵".to_string(), "汪".to_string()], "zh"),
        [tier(0, &["思考中", "喵", "汪"])]
    );
}

#[test]
fn nothing_on_means_empty_tiers() {
    assert_eq!(
        merge(&TIERS, &[], &[" ".to_string()], "zh"),
        [tier(0, &[]), tier(30, &[]), tier(90, &[])]
    );
    assert!(merge(&[], &[], &["喵".to_string()], "zh").is_empty());
}
