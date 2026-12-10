//! 扩展回应里给人看的那一句怎么查（施工 PK-H1）：自己的包、英文那一份里有、字段对得上占位的收；别的包的、没有的、字段多了少了、
//! 写法不对的不收，说是哪一种。真核心里记进日志、换成字、不进请求的由 `tests/provide_human.rs` 看。

use serde_json::json;

use super::*;

/// 一个包文件夹，`human/en.json` 里 `said` 写着 `said`。
fn package(said: Value) -> crate::test_support::TempDir {
    let (_, dir) = crate::test_support::temp_root("said");
    std::fs::create_dir_all(dir.join("human")).expect("建得了");
    std::fs::write(dir.join("human/en.json"), json!({"said": said}).to_string()).expect("写得进");
    dir
}

#[test]
fn a_phrase_of_its_own_package_with_matching_fields_is_kept() {
    let dir = package(json!({"sent": "Sent to {to}", "done": "Done"}));
    let checked = check(
        "bridge",
        Some(dir.to_path_buf()),
        json!({"key": "software/bridge/sent", "fields": {"to": "Alice"}}),
    );
    assert_eq!(
        checked,
        Ok(Said::new("software/bridge/sent").with("to", "Alice"))
    );
    let checked = check(
        "bridge",
        Some(dir.to_path_buf()),
        json!({"key": "software/bridge/done"}),
    );
    assert_eq!(
        checked,
        Ok(Said::new("software/bridge/done")),
        "没有占位的不写字段"
    );
}

#[test]
fn a_wrong_phrase_is_refused_with_why() {
    let dir = package(json!({"sent": "Sent to {to}"}));
    let at = || Some(dir.to_path_buf());
    for (human, why) in [
        // 借别的包的字、只写包名、不带前缀。
        (
            json!({"key": "software/other/sent", "fields": {"to": "A"}}),
            "not_own",
        ),
        (json!({"key": "software/bridge"}), "not_own"),
        (json!({"key": "software/bridge/"}), "not_own"),
        (
            json!({"key": "software/bridgeX/sent", "fields": {"to": "A"}}),
            "not_own",
        ),
        (
            json!({"key": "bridge/sent", "fields": {"to": "A"}}),
            "not_own",
        ),
        (
            json!({"key": "core/tool-results/unavailable", "fields": {"name": "x"}}),
            "not_own",
        ),
        // 词表里没有的。
        (json!({"key": "software/bridge/nope"}), "unknown"),
        // 字段少了、多了、换了名字。
        (json!({"key": "software/bridge/sent"}), "fields"),
        (
            json!({"key": "software/bridge/sent", "fields": {"to": "A", "extra": "B"}}),
            "fields",
        ),
        (
            json!({"key": "software/bridge/sent", "fields": {"who": "A"}}),
            "fields",
        ),
        // 写法不对：值不是字、没有 key、不是对象。
        (
            json!({"key": "software/bridge/sent", "fields": {"to": 3}}),
            "shape",
        ),
        (json!({"fields": {"to": "A"}}), "shape"),
        (json!("software/bridge/sent"), "shape"),
    ] {
        assert_eq!(check("bridge", at(), human.clone()), Err(why), "{human}");
    }
    // 找不到这个包的、包里没有字的，都当没有这一句。
    assert_eq!(
        check(
            "bridge",
            None,
            json!({"key": "software/bridge/sent", "fields": {"to": "A"}})
        ),
        Err("unknown")
    );
}
