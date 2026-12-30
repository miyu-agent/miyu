//! 找（施工 6-4）：每个词都要、不分大小写、中文不分词；新的在前；一条一行，摘命中前后的文字，空白收成一个空格；
//! 往前翻。

use super::*;

/// 几句人说的话，第 `k` 句是第 `k + 1` 条，隔一分钟一句。
fn said(texts: &[&str]) -> Vec<Vec<Event>> {
    let events = texts
        .iter()
        .enumerate()
        .map(|(k, text)| {
            let at = format!("2026-09-29T05:{:02}:00.000Z", k);
            event(
                k as u64 + 1,
                &at,
                "message.user",
                None,
                alice(),
                json!({"blocks": [{"type": "text", "text": text}]}),
            )
        })
        .collect();
    vec![events]
}

#[tokio::test]
async fn every_word_must_be_there_in_any_case() {
    let log = || {
        said(&[
            "数据库那张表改成按会话分区",
            "Partition the TABLE by session",
            "the table stays",
            "别再用一张大表",
        ])
    };
    let found = |query: &str| {
        let log = log();
        let query = query.to_string();
        async move { seqs(&run_on(log, json!({ "query": query })).await) }
    };
    // 新的在前。
    assert_eq!(found("table").await, [3, 2]);
    assert_eq!(found("table session").await, [2]);
    assert_eq!(found("PARTITION table").await, [2]);
    // 中文不分词：照原样比。
    assert_eq!(found("分区").await, [1]);
    assert_eq!(found("大表").await, [4]);
    assert_eq!(found("表").await, [4, 1]);
    assert_eq!(found("table 大表").await, Vec::<u64>::new());
}

#[tokio::test]
async fn a_line_shows_the_first_hit_with_its_surroundings() {
    let long = format!("{}needle{}", "a ".repeat(200), " b".repeat(200));
    let done = run_on(
        said(&["short one\n  with   gaps", &long]),
        json!({"query": "needle"}),
    )
    .await;
    let line = text(&done);
    let line = line.strip_suffix('\n').expect("一行");
    let (head, snippet) = line.split_once(": ").expect("头和摘的一段");
    assert_eq!(head, "#2 2026-09-29 14:01 user");
    assert!(
        snippet.starts_with('…') && snippet.ends_with('…'),
        "{snippet}"
    );
    let inner: String = snippet.trim_matches('…').to_string();
    assert_eq!(inner.chars().count(), 200);
    assert!(inner.contains("needle"));
    // 命中大约在中间。
    let at = inner.find("needle").unwrap();
    assert!((80..=110).contains(&at), "{at}");
    // 短的整条给，空白收成一个空格。
    let done = run_on(
        said(&["short one\n  with   gaps"]),
        json!({"query": "WITH"}),
    )
    .await;
    assert_eq!(
        text(&done),
        "#1 2026-09-29 14:00 user: short one with gaps\n"
    );
}

#[tokio::test]
async fn older_results_are_one_page_further() {
    let texts: Vec<String> = (1..=5).map(|k| format!("note {k}")).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let done = run_on(said(&texts), json!({"query": "note", "limit": 2})).await;
    assert_eq!(
        text(&done),
        "#5 2026-09-29 14:04 user: note 5\n#4 2026-09-29 14:03 user: note 4\n(2 of 5 results. Older: to=3.)\n"
    );
    assert!(
        human(&done).contains("history/found") && human(&done).contains("\"5\""),
        "{}",
        human(&done)
    );
    let done = run_on(said(&texts), json!({"query": "note", "limit": 2, "to": 3})).await;
    assert_eq!(seqs(&done), [3, 2]);
    assert!(text(&done).ends_with("(2 of 3 results. Older: to=1.)\n"));
    let done = run_on(said(&texts), json!({"query": "note", "to": 1})).await;
    assert_eq!(text(&done), "#1 2026-09-29 14:00 user: note 1\n");
}

#[tokio::test]
async fn nothing_found_is_not_an_error() {
    let done = run_on(said(&["hello"]), json!({"query": "bye"})).await;
    assert!(!done.error);
    assert_eq!(text(&done), "No entries found\n");
    assert!(human(&done).contains("history/none"), "{}", human(&done));
}

#[tokio::test]
async fn a_long_entry_shows_a_later_hit_as_well_as_the_instruction() {
    let archive = format!(
        "记住 APPROVAL TOKEN。\n{}\n货位甲 approval token SEPIA-597184\n{}",
        "已审核的仓库记录。\n".repeat(1900),
        "继续审核的仓库记录。\n".repeat(1900)
    );
    let done = run_on(
        said(&[&archive, "另一份 APPROVAL TOKEN BIRCH-196411"]),
        json!({"query": "approval token", "by": "user"}),
    )
    .await;
    assert_eq!(seqs(&done), [2, 1]);
    let output = text(&done);
    let line = output.lines().last().expect("第一份清单");
    let (_, snippet) = line.split_once(": ").expect("头和摘录");
    assert!(snippet.starts_with("记住 APPROVAL TOKEN"), "{snippet}");
    assert!(
        snippet.contains("货位甲 approval token SEPIA-597184"),
        "{snippet}"
    );
    assert!(snippet.chars().count() <= 202, "{snippet}");
}

#[tokio::test]
async fn the_longest_word_can_show_a_separate_match_with_unicode_folding() {
    let archive = format!(
        "说明 audit。{} 货位甲 İSTANBUL CODE-321 {}",
        "其他正文 ".repeat(300),
        "无关记录 ".repeat(300),
    );
    let done = run_on(said(&[&archive]), json!({"query": "audit i\u{307}stanbul"})).await;
    let output = text(&done);
    let (_, snippet) = output.trim_end().split_once(": ").expect("头和摘录");
    assert!(snippet.starts_with("说明 audit"), "{snippet}");
    assert!(snippet.contains("货位甲 İSTANBUL CODE-321"), "{snippet}");
    assert_eq!(snippet.chars().filter(|c| *c != '…').count(), 200);
}

#[tokio::test]
async fn two_far_apart_matches_can_use_the_full_excerpt_budget() {
    let long = format!(
        "{}needle first{}needle last{}",
        "前".repeat(500),
        "中".repeat(500),
        "后".repeat(500)
    );
    let done = run_on(said(&[&long]), json!({"query": "needle"})).await;
    let output = text(&done);
    let (_, snippet) = output.trim_end().split_once(": ").expect("头和摘录");
    assert!(snippet.contains("needle first"), "{snippet}");
    assert!(snippet.contains("needle last"), "{snippet}");
    assert_eq!(snippet.matches('…').count(), 3);
    assert_eq!(snippet.chars().count(), 203);
}

#[tokio::test]
async fn a_word_too_long_to_split_keeps_the_original_window() {
    let keyword = "长".repeat(150);
    let long = format!("前{keyword}第一处{}后{keyword}第二处", "中".repeat(500));
    let done = run_on(said(&[&long]), json!({"query": keyword})).await;
    let output = text(&done);
    let (_, snippet) = output.trim_end().split_once(": ").expect("头和摘录");
    assert!(snippet.contains(&keyword), "{snippet}");
    assert!(snippet.contains("第一处"), "{snippet}");
    assert!(!snippet.contains("第二处"), "{snippet}");
    assert_eq!(snippet.chars().count(), 201);
}
