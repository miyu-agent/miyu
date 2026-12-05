//! 工具的测试：参数修正的每一种还原；还原不了的不换；字符串不碰；没写的当空对象；
//! 不是对象的报错；参数格式读不了、没有 properties 的原样过；访问类别的写法，哪几类算写入。

use super::*;

const SCHEMA: &str = r#"{"type":"object","properties":{"path":{"type":"string"},"paths":{"type":"array"},"options":{"type":"object"},"limit":{"type":"integer"},"ratio":{"type":"number"},"all":{"type":"boolean"},"loose":{}},"required":["path"]}"#;

fn schema(text: &str) -> RawJson {
    serde_json::from_str(text).unwrap()
}

fn repaired(args: &str) -> String {
    repair(&schema(SCHEMA), args).unwrap()
}

#[test]
fn each_declared_shape_is_restored_from_a_string() {
    for (args, expected) in [
        (r#"{"paths":"[\"a\",\"b\"]"}"#, r#"{"paths":["a","b"]}"#),
        (
            r#"{"options":"{\"deep\":true}"}"#,
            r#"{"options":{"deep":true}}"#,
        ),
        (r#"{"limit":"20"}"#, r#"{"limit":20}"#),
        (r#"{"ratio":" 0.5 "}"#, r#"{"ratio":0.5}"#),
        (r#"{"all":"False"}"#, r#"{"all":false}"#),
    ] {
        assert_eq!(repaired(args), expected, "{args}");
    }
}

#[test]
fn what_cannot_be_restored_or_is_a_string_is_left_alone() {
    for args in [
        r#"{"limit":"twenty"}"#,
        r#"{"ratio":"NaN"}"#,
        r#"{"paths":"a,b"}"#,
        r#"{"options":"[1]"}"#,
        r#"{"all":"yes"}"#,
        r#"{"path":"[\"looks\",\"like\",\"json\"]"}"#,
        r#"{"loose":"20"}"#,
        r#"{"extra":"20"}"#,
        r#"{ "limit": 20 }"#,
    ] {
        assert_eq!(repaired(args), args, "没改的原文照交");
    }
}

#[test]
fn only_changed_arguments_are_rewritten_and_the_rest_are_kept() {
    let out = repaired(r#"{"path":"src","limit":"3"}"#);
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["path"], "src");
    assert_eq!(value["limit"], 3);
}

#[test]
fn empty_arguments_are_an_empty_object() {
    assert_eq!(repaired(""), "{}");
    assert_eq!(repaired("  \n"), "{}");
}

#[test]
fn arguments_that_are_not_an_object_are_refused() {
    for args in ["[1,2]", "null", "\"src\"", "{\"path\":", "20"] {
        assert_eq!(repair(&schema(SCHEMA), args), Err(NotAnObject), "{args}");
    }
}

#[test]
fn raw_control_characters_inside_strings_are_escaped() {
    // 施工 JF-1：模型把换行、制表符原样写进了字符串（2026-12-05 量到的一次大段 JS 的 edit）。
    let args = "{\"path\":\"one\n\ttwo\r\",\"limit\":\"2\"}";
    let value: Value = serde_json::from_str(&repaired(args)).unwrap();
    assert_eq!(value["path"], "one\n\ttwo\r");
    assert_eq!(value["limit"], 2, "语法补好了，类型照样还原");
    let plain: Value = serde_json::from_str(&repaired("{\"loose\":\"a\u{1}b\"}")).unwrap();
    assert_eq!(plain["loose"], "a\u{1}b", "没有类型要还原的也交回补好的");
}

#[test]
fn a_quote_that_cannot_end_a_string_is_kept_as_a_quote() {
    // 施工 JF-1：一大段 HTML 里有一处引号漏了转义，同一段别的都转义了（2026-12-05 量到的另一次）。
    let args = r#"{"path":"<h2>t</h2>\n<div class="charts">\n  <div class=\"card\">"}"#;
    let value: Value = serde_json::from_str(&repaired(args)).unwrap();
    assert_eq!(
        value["path"],
        "<h2>t</h2>\n<div class=\"charts\">\n  <div class=\"card\">"
    );
}

#[test]
fn what_could_be_the_end_of_a_string_is_not_guessed() {
    // 引号后面是逗号、冒号、括号的，可能真是到头了：不猜，照旧报不是对象。补完还读不成的也一样。
    for args in [
        r#"{"path":"say "hi", ok"}"#,
        r#"{"path":"a", }"#,
        "{\"path\":\"a\n",
        "[\"a\nb\"]",
    ] {
        assert_eq!(repair(&schema(SCHEMA), args), Err(NotAnObject), "{args}");
    }
}

#[test]
fn a_schema_without_properties_passes_arguments_through() {
    let loose = schema(r#"{"type":"object"}"#);
    assert_eq!(
        repair(&loose, r#"{"limit":"20"}"#).unwrap(),
        r#"{"limit":"20"}"#
    );
}

#[test]
fn access_is_written_as_text_and_unknown_kinds_are_kept() {
    for (text, access) in [
        ("read", Access::Read),
        ("write", Access::Write),
        ("execute", Access::Execute),
        ("network", Access::Network),
        ("outbound", Access::Outbound),
        ("venue", Access::Venue),
        ("install", Access::Install),
    ] {
        let json = format!("\"{text}\"");
        assert_eq!(serde_json::from_str::<Access>(&json).unwrap(), access);
        assert_eq!(serde_json::to_string(&access).unwrap(), json);
    }
    let clipboard: Access = serde_json::from_str("\"clipboard\"").unwrap();
    assert_eq!(clipboard, Access::Other("clipboard".to_string()));
    assert_eq!(serde_json::to_string(&clipboard).unwrap(), "\"clipboard\"");
}

#[test]
fn writing_files_and_unknown_kinds_count_as_writing() {
    let writes: Vec<bool> = [
        Access::Read,
        Access::Write,
        Access::Execute,
        Access::Network,
        Access::Outbound,
        Access::Venue,
        Access::Install,
        Access::Other("clipboard".to_string()),
    ]
    .iter()
    .map(Access::writes)
    .collect();
    // 在场所里做的事（施工 O-31 前）不算写入：只读开着也照做，和在场所里回话一样。改装了什么的（施工 F-10 下）算。
    assert_eq!(
        writes,
        [false, true, false, false, false, false, true, true]
    );
}

/// 嵌套的格式：`edits` 是一组对象，`sizes` 是一组整数，`inner.deep.n` 在两层对象里。
const NESTED: &str = r#"{"type":"object","properties":{"edits":{"type":"array","items":{"type":"object","properties":{"old_string":{"type":"string"},"replace_all":{"type":"boolean"}}}},"sizes":{"type":"array","items":{"type":"integer"}},"inner":{"type":"object","properties":{"deep":{"type":"object","properties":{"n":{"type":"integer"}}}}}}}"#;

/// 嵌套的也修（施工 4-9 再补二）：数组的每一项照 `items`，对象的各格照 `properties`；写成字符串的数组、对象还原出来
/// 以后，里面的接着修；声明成字符串的照旧不碰，修不了的原文照交。
#[test]
fn nested_arguments_are_repaired_too() {
    let nested = |args: &str| repair(&schema(NESTED), args).unwrap();
    for (args, expected) in [
        (
            r#"{"edits":[{"old_string":"true","replace_all":"true"}]}"#,
            r#"{"edits":[{"old_string":"true","replace_all":true}]}"#,
        ),
        (r#"{"sizes":["1"," 2 ",3]}"#, r#"{"sizes":[1,2,3]}"#),
        (
            r#"{"inner":{"deep":{"n":"7"}}}"#,
            r#"{"inner":{"deep":{"n":7}}}"#,
        ),
        (
            r#"{"edits":"[{\"replace_all\":\"False\"}]"}"#,
            r#"{"edits":[{"replace_all":false}]}"#,
        ),
    ] {
        assert_eq!(nested(args), expected, "{args}");
    }
    for args in [
        r#"{"edits":[{"old_string":"1","replace_all":"maybe"}]}"#,
        r#"{"sizes":["x"]}"#,
        r#"{"inner":{"deep":"n"}}"#,
    ] {
        assert_eq!(nested(args), args, "修不了的原文照交");
    }
}
