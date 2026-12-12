//! 并进旧的自定义词（`status_words/moved.rs`）：并集照先后去重、旧键全删、「只用自定义词」开着又有词的才停出厂词包、没有旧键
//! 的一个字节不动；出厂的计划读得懂。

use std::path::Path;

use super::{Moved, Plan, moved};

fn plan() -> Plan {
    Plan::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources")).expect("读得懂")
}

#[test]
fn the_shipped_plan_names_both_heads_and_the_shipped_pack() {
    let plan = plan();
    assert_eq!(plan.words, ["web.status_words", "tui.status_words"]);
    assert_eq!(
        plan.only,
        ["web.status_words_only", "tui.status_words_only"]
    );
    assert_eq!(plan.shipped, "status-words");
}

#[test]
fn both_lists_join_in_order_and_the_old_keys_go() {
    let text = "#:schema x\n[ui]\nlanguage = \"zh\"\n\n[web]\nstatus_words = [\"甲\", \" 乙 \", \"\"]\nstatus_words_only = false\ntheme = \"night\"\n\n[tui]\nstatus_words = [\"乙\", \"丙\"]\n";
    let Moved {
        text,
        stop_shipped,
        wrong_type,
    } = moved(text, &plan()).expect("并了");
    assert_eq!(
        text,
        "#:schema x\n[ui]\nlanguage = \"zh\"\nstatus_words = [\"甲\", \"乙\", \"丙\"]\n\n[web]\ntheme = \"night\"\n"
    );
    assert!(!stop_shipped, "没开只用自定义词");
    assert!(wrong_type.is_empty());
}

#[test]
fn words_already_in_the_new_key_come_first() {
    let text = "[ui]\nstatus_words = [\"新\"]\n\n[tui]\nstatus_words = [\"旧\", \"新\"]\n";
    let moved = moved(text, &plan()).expect("并了");
    assert_eq!(moved.text, "[ui]\nstatus_words = [\"新\", \"旧\"]\n");
}

#[test]
fn only_custom_words_with_words_stops_the_shipped_pack() {
    let text = "[web]\nstatus_words = [\"甲\"]\n\n[tui]\nstatus_words_only = true\n";
    let moved = moved(text, &plan()).expect("并了");
    assert!(moved.stop_shipped);
    assert_eq!(
        moved.text,
        "[tui]\nstatus_words_only = true\n\n[ui]\nstatus_words = [\"甲\"]\n"
    );
    // 停包生效后再清掉合法的 `only` 旧键。
    assert_eq!(
        clear_only(&moved.text, &plan()),
        "[ui]\nstatus_words = [\"甲\"]\n"
    );
    // 开着却一个词都没有：以前照旧用出厂词，现在也不停；旧键照样删掉。
    let empty = moved_of("[web]\nstatus_words_only = true\nstatus_words = []\n");
    assert!(!empty.stop_shipped);
    assert_eq!(empty.text, "");
}

#[test]
fn nothing_old_changes_nothing() {
    for text in [
        "",
        "[ui]\nstatus_words = [\"新\"]\n",
        "[web]\ntheme = \"night\"\n",
        "not toml = = =",
    ] {
        assert_eq!(moved(text, &plan()), None, "{text}");
    }
}

#[test]
fn dotted_and_inline_writings_are_found() {
    let dotted = moved_of("tui.status_words = [\"点\"]\nweb = { status_words_only = true }\n");
    assert!(dotted.stop_shipped);
    assert!(dotted.text.contains("\"点\""), "{}", dotted.text);
    assert!(!dotted.text.contains("tui."), "{}", dotted.text);
    assert!(dotted.text.contains("status_words_only"), "{}", dotted.text);
    let after = clear_only(&dotted.text, &plan());
    assert!(!after.contains("status_words_only"), "{after}");
}

#[test]
fn wrong_type_old_values_are_left_untouched_and_reported() {
    let text = "[web]\nstatus_words = [\"甲\", 123]\nstatus_words_only = \"true\"\n\n[tui]\nstatus_words = \"单个\"\n";
    let got = moved_of(text);
    assert!(!got.stop_shipped);
    assert_eq!(got.text, text);
    assert_eq!(
        got.wrong_type,
        [
            "web.status_words",
            "tui.status_words",
            "web.status_words_only"
        ]
    );
    assert_eq!(clear_only(text, &plan()), text);
}

fn moved_of(text: &str) -> Moved {
    moved(text, &plan()).expect("并了")
}
use super::clear_only;
