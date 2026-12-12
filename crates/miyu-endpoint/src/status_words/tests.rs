//! 出厂的两样对得上（施工 RW-1）：节奏的资源读得懂、档从小到大；出厂词包读得成，每一档的秒数都是节奏里有的那一档，三种语言
//! 每一档都有词。

use std::path::{Path, PathBuf};

use super::Rhythm;

/// 源码树的资源目录。
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources")
}

#[test]
fn the_shipped_rhythm_reads() {
    let rhythm = Rhythm::load(&resources()).expect("读得懂");
    assert_eq!(rhythm.tiers, [0, 30, 90]);
    assert!(rhythm.dwell_ms[0] <= rhythm.dwell_ms[1]);
    assert!(rhythm.idle_ms[0] <= rhythm.idle_ms[1]);
}

#[test]
fn the_shipped_word_pack_fills_every_tier_in_every_language() {
    let rhythm = Rhythm::load(&resources()).expect("读得懂");
    let text = std::fs::read_to_string(resources().join("packages/status-words/package.toml"))
        .expect("在");
    let manifest = miyu_config::package::read(&text).expect("读得成");
    assert_eq!(manifest.kind, miyu_config::package::PackageKind::Bundle);
    let words = manifest.status_words.expect("带词");
    assert!(words.every.is_empty(), "出厂的词都分档");
    let afters: Vec<u64> = words.tiers.iter().map(|tier| tier.after).collect();
    assert_eq!(afters, rhythm.tiers);
    for tier in &words.tiers {
        for language in miyu_config::phrases::LANGUAGES {
            let list = tier.words.get(language);
            assert!(
                list.is_some_and(|list| !list.is_empty()),
                "{} 秒那一档没有 {language}",
                tier.after
            );
        }
    }
}
