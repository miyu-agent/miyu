//! 施工 PC-5 加的类型 `effort`：一档思考强度的名字，1 到 32 个字符、没有控制字符（同 `model.call` 的 `effort`，
//! [`crate::effort_written`]）。带它跟着的那一项的键，查值不看它。怎么查、从 TOML 和协议读、Schema 写成什么、说成什么话。

use std::borrow::Cow;

use crate::item::{Item, Kind, Layer};
use crate::problem::Code;
use crate::schema::render;
use crate::test_support::{item, words};

const KIND: Kind = Kind::Effort {
    model: "bot.judge.model",
};

fn text(text: &str) -> crate::Value {
    crate::Value::Text(Cow::Owned(text.to_string()))
}

#[test]
fn a_level_name_of_1_to_32_characters_is_accepted() {
    for good in ["high", "off", "xhigh", "思考", &"a".repeat(32)] {
        assert_eq!(KIND.check(&text(good)), Ok(()), "{good}");
    }
    for bad in ["", &"a".repeat(33), "hi\tgh", "high\n"] {
        assert_eq!(KIND.check(&text(bad)), Err(Code::BadFormat), "{bad:?}");
    }
    assert_eq!(KIND.check(&crate::Value::Int(3)), Err(Code::WrongType));
    assert_eq!(KIND.from_env("high"), None, "环境变量不压过它");
    assert!(crate::effort_written("max"));
    assert!(!crate::effort_written(""));
}

#[test]
fn it_is_named_effort_and_reads_like_text() {
    assert_eq!(KIND.as_str(), "effort");
    assert_eq!(
        crate::edit::from_json(KIND, &serde_json::json!("low")),
        Some(text("low"))
    );
    assert_eq!(crate::edit::from_json(KIND, &serde_json::json!(1)), None);
    assert_eq!(crate::edit::input(KIND, "low"), Some(text("low")));
    let value = toml_edit::Value::from("medium");
    assert_eq!(crate::parse::read(KIND, &value), Some(text("medium")));
    assert!(
        crate::list::check(&[Item {
            kind: KIND,
            default: None,
            ..item("bot.judge.effort", &[], "")
        }])
        .is_empty()
    );
}

#[test]
fn the_schema_and_the_words_say_a_short_level_name() {
    let items: Vec<Item> = vec![Item {
        kind: KIND,
        default: None,
        ..item("bot.effort", &[], "")
    }];
    let said = words(&items);
    let schema = render(&items, Layer::System, &said).expect("字齐全");
    let json: serde_json::Value = serde_json::from_str(&schema).expect("是 JSON");
    let leaf = &json["properties"]["bot"]["properties"]["effort"];
    assert_eq!(leaf["type"], "string", "{leaf}");
    assert_eq!(leaf["minLength"], 1, "{leaf}");
    assert_eq!(leaf["maxLength"], 32, "{leaf}");
    let expected = crate::words::expected(&said, KIND).expect("有字");
    assert!(expected.contains("32"), "{expected}");
}
