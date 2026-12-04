//! 截过的第一句话加省略号（施工 PV-5，`store/index.md`「一行记什么」的 `preview`）：超过 50 个字的截到 49 个字、去掉末尾空白、
//! 加「…」，总数仍不超过 50 个字；正好 50 个字的、没截的不加。人说的第一句照这个取法。

use super::*;

/// 第一句话是 `text` 的会话那一行的 `preview`。
fn first(text: &str) -> String {
    let mut row = Row::new(id(), &created()).unwrap();
    let blocks = serde_json::json!([{"type": "text", "text": text}]).to_string();
    row.see(&said(2, &blocks));
    row.preview
}

#[test]
fn a_clipped_first_line_ends_with_an_ellipsis() {
    let fifty = "长".repeat(50);
    let clipped = format!("{}…", "长".repeat(49));
    assert_eq!(first("短短一句"), "短短一句", "没截的不加");
    assert_eq!(first(&fifty), fifty, "正好 50 个字的不加");
    assert_eq!(
        first(&format!("{fifty}长")),
        clipped,
        "51 个字的截到 49 个加「…」"
    );
    assert_eq!(first(&format!("{fifty}\n第二行")), fifty, "只看第一行");
    let spaced = format!("{} 尾巴", "长".repeat(48));
    assert_eq!(
        first(&spaced),
        format!("{}…", "长".repeat(48)),
        "截完末尾的空白先去掉"
    );
    assert!(
        first(&"长".repeat(80)).chars().count() <= 50,
        "总数不超过 50 个字"
    );
}
