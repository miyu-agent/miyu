//! 搜到的排哪一档（施工 PK-10）：编号、当前语言的名字在前，当前语言的说明其次，别的语言、来源仓库最后；有一个词对不上的不列。

use serde_json::json;

use super::*;

/// 朗读：编号、中文名都不含 voice，英文说明、来源仓库含。
fn say() -> Entry {
    serde_json::from_value(json!({
        "id": "say", "version": "1.0",
        "name": {"en": "Say", "zh": "朗读"},
        "summary": {"en": "Reads replies aloud with a cloud voice", "zh": "用云端的语音合成把回复念出来"},
        "origin": "github.com/miyu-agent/miyu-voice", "files": [],
    }))
    .expect("读得成")
}

fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

#[test]
fn hits_rank_by_where_they_land() {
    let say = say();
    assert_eq!(
        rank(&say, &words(""), "zh"),
        Some(Hit::Name),
        "没有词的都列"
    );
    assert_eq!(rank(&say, &words("SAY"), "zh"), Some(Hit::Name), "编号");
    assert_eq!(
        rank(&say, &words("朗读"), "zh"),
        Some(Hit::Name),
        "当前语言的名字"
    );
    assert_eq!(
        rank(&say, &words("语音"), "zh"),
        Some(Hit::Summary),
        "当前语言的说明"
    );
    assert_eq!(
        rank(&say, &words("voice"), "zh"),
        Some(Hit::Elsewhere),
        "别的语言的说明"
    );
    assert_eq!(
        rank(&say, &words("miyu-voice"), "zh"),
        Some(Hit::Elsewhere),
        "来源仓库"
    );
    assert_eq!(
        rank(&say, &words("voice"), "en"),
        Some(Hit::Summary),
        "英文界面那是当前语言"
    );
    assert_eq!(
        rank(&say, &words("朗读 cloud"), "zh"),
        Some(Hit::Elsewhere),
        "对得最远的那个词定档"
    );
}

#[test]
fn a_word_nowhere_or_only_in_the_owner_misses() {
    let say = say();
    assert_eq!(rank(&say, &words("朗读 piano"), "zh"), None, "几个词都得有");
    assert_eq!(
        rank(&say, &words("github"), "zh"),
        None,
        "来源仓库只认最后一段"
    );
    assert_eq!(rank(&say, &words("miyu-agent"), "zh"), None);
}
