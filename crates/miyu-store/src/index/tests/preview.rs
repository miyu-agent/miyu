//! 截过的第一句话加省略号（施工 PV-5，`store/index.md`「一行记什么」的 `preview`）：超过 50 个字的截到 49 个字、去掉末尾空白、
//! 加「…」，总数仍不超过 50 个字；正好 50 个字的、没截的不加。人说的第一句、只在空会话里 `/goal` 开的目标原文一个取法。

use super::*;

/// 第一句话是 `text` 的会话那一行的 `preview`。
fn first(text: &str) -> String {
    let mut row = Row::new(id(), &created()).unwrap();
    let blocks = serde_json::json!([{"type": "text", "text": text}]).to_string();
    row.see(&said(2, &blocks));
    row.preview
}

/// 目标原文是 `text` 的、`/goal` 开的会话那一行的 `preview`。
fn goal(text: &str) -> String {
    let mut row = Row::new(id(), &created()).unwrap();
    let body = serde_json::json!({"text": text}).to_string();
    row.see(&event(&format!(
        r#"{{"seq":2,"at":"2026-09-25T09:00:00.000Z","kind":"goal.set","by":{{"kind":"person"}},"cause":"c2","body":{body}}}"#
    )));
    row.preview
}

#[test]
fn a_clipped_first_line_ends_with_an_ellipsis() {
    let fifty = "长".repeat(50);
    let clipped = format!("{}…", "长".repeat(49));
    for (take, kind) in [(first as fn(&str) -> String, "第一句"), (goal, "目标")] {
        assert_eq!(take("短短一句"), "短短一句", "{kind}：没截的不加");
        assert_eq!(take(&fifty), fifty, "{kind}：正好 50 个字的不加");
        assert_eq!(
            take(&format!("{fifty}长")),
            clipped,
            "{kind}：51 个字的截到 49 个加「…」"
        );
        assert_eq!(
            take(&format!("{fifty}\n第二行")),
            fifty,
            "{kind}：只看第一行"
        );
        let spaced = format!("{} 尾巴", "长".repeat(48));
        assert_eq!(
            take(&spaced),
            format!("{}…", "长".repeat(48)),
            "{kind}：截完末尾的空白先去掉"
        );
        assert!(
            take(&"长".repeat(80)).chars().count() <= 50,
            "{kind}：总数不超过 50 个字"
        );
    }
}
