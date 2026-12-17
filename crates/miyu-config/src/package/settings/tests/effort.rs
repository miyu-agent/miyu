//! 选思考强度（施工 PC-5，设计 53 第四节）：`type = "effort"` 带 `model`，指这个包自己的一项 `type = "model"`（写法同
//! `shown_when` 的键）。读成 [`SettingKind::Effort`]，拼成配置项是 [`Kind::Effort`]、带指的那一项的完整键；`model` 指错报
//! `bad_effort_model`，列表的元素、一组字段的字段不行，别的类型的格不认。

use super::*;

/// 选模型的一项 `judge.model` 和跟着它的 `judge.effort`：`rest` 接在 `judge.effort` 那张表后面。
fn judge(rest: &str) -> String {
    format!(
        "[settings.judge]\nname = {{ en = \"Judge\" }}\n\n[settings.judge.model]\ntype = \"model\"\nname = {{ en = \"Model\" }}\n\n[settings.judge.effort]\ntype = \"effort\"\nname = {{ en = \"Effort\" }}\n{rest}\n"
    )
}

/// 读成的全部项。
fn all(text: &str) -> Vec<Setting> {
    read(&web(text)).expect("读得成").settings
}

#[test]
fn an_effort_follows_a_model_setting_of_the_same_package() {
    let grouped = all(&judge("model = \"judge.model\"\ndefault = \"high\""));
    let effort = &grouped[1];
    assert_eq!(effort.name, "judge.effort");
    assert_eq!(
        effort.kind,
        SettingKind::Effort {
            model: "judge.model".to_string()
        }
    );
    assert_eq!(effort.default, Some(Value::Text("high".into())));
    let built = items("bot", "talk", &grouped);
    assert_eq!(
        (built[1].kind, built[1].ui.control),
        (
            Kind::Effort {
                model: "talk.judge.model"
            },
            Control::Text
        ),
        "键照前缀写全，同指的那一项自己的键"
    );
    assert_eq!(built[0].key, "talk.judge.model");
    // 不在组里的写名字；指写在后面的项也行。
    let plain = all(
        "[settings.effort]\ntype = \"effort\"\nmodel = \"model\"\nname = { en = \"E\" }\n\n[settings.model]\ntype = \"model\"\nname = { en = \"M\" }\n",
    );
    assert_eq!(
        plain[0].kind,
        SettingKind::Effort {
            model: "model".to_string()
        }
    );
    assert_eq!(
        items("bot", "bot", &plain)[0].kind,
        Kind::Effort { model: "bot.model" }
    );
}

#[test]
fn a_default_is_checked_like_a_value() {
    let longest = format!("model = \"judge.model\"\ndefault = \"{}\"", "a".repeat(32));
    assert_eq!(all(&judge(&longest)).len(), 2, "32 个字符的收");
    for (rest, why) in [
        ("default = \"\"".to_string(), "空的"),
        (format!("default = \"{}\"", "a".repeat(33)), "33 个字符"),
        ("default = \"hi\\tgh\"".to_string(), "带控制字符"),
        ("default = 3".to_string(), "不是字"),
    ] {
        assert_eq!(
            wrong(&judge(&format!("model = \"judge.model\"\n{rest}"))),
            Code::BadDefault,
            "{why}"
        );
    }
}

#[test]
fn a_wrong_model_is_a_problem() {
    let records = "\n[settings.accounts]\ntype = \"list\"\nelement = \"record\"\nname = { en = \"A\" }\n\n[settings.accounts.fields.model]\ntype = \"model\"\nname = { en = \"M\" }\n";
    let listed =
        "\n[settings.models]\ntype = \"list\"\nelement = \"model\"\nname = { en = \"Ms\" }\n";
    let worded = "\n[settings.words]\ntype = \"text\"\nname = { en = \"W\" }\n";
    let cases = [
        (String::new(), "没写"),
        ("model = 1".to_string(), "不是字"),
        ("model = \"judge.gone\"".to_string(), "没有这一项"),
        ("model = \"model\"".to_string(), "组里的没写组名"),
        ("model = \"bot.judge.model\"".to_string(), "写全了前缀"),
        ("model = \"judge.effort\"".to_string(), "是它自己"),
        (format!("model = \"words\"\n{worded}"), "不是 model"),
        (format!("model = \"models\"\n{listed}"), "是模型的列表"),
        (
            format!("model = \"accounts.model\"\n{records}"),
            "是一组字段里的字段",
        ),
    ];
    for (rest, why) in cases {
        let problem = read(&web(&judge(&rest))).expect_err(why);
        assert_eq!(problem.code, Code::BadEffortModel, "{why}：{problem:?}");
        assert_eq!(problem.detail, "settings.judge.effort.model", "{why}");
        assert!(problem.line.is_some(), "{why}：报在那一行");
    }
}

#[test]
fn an_effort_is_not_an_element_or_a_field() {
    assert_eq!(
        wrong(
            "[settings.efforts]\ntype = \"list\"\nelement = \"effort\"\nmodel = \"model\"\nname = { en = \"E\" }\n\n[settings.model]\ntype = \"model\"\nname = { en = \"M\" }\n"
        ),
        Code::BadElement,
        "列表的元素"
    );
    assert_eq!(
        wrong(
            "[settings.rooms]\ntype = \"list\"\nelement = \"record\"\nname = { en = \"R\" }\n\n[settings.rooms.fields.model]\ntype = \"model\"\nname = { en = \"M\" }\n\n[settings.rooms.fields.effort]\ntype = \"effort\"\nmodel = \"model\"\nname = { en = \"E\" }\n"
        ),
        Code::BadType,
        "一组字段里的字段"
    );
}

#[test]
fn keys_of_other_types_are_unknown() {
    for stray in [
        "max = 10",
        "lines = true",
        "choices = [\"a\", \"b\"]",
        "choices_from = \"levels\"",
        "min = 1",
        "element = \"text\"",
    ] {
        assert_eq!(
            wrong(&judge(&format!("model = \"judge.model\"\n{stray}"))),
            Code::UnknownKey,
            "{stray}"
        );
    }
    // 别的类型写 `model` 也不认。
    assert_eq!(
        wrong("[settings.x]\ntype = \"text\"\nmodel = \"y\"\nname = { en = \"X\" }\n"),
        Code::UnknownKey
    );
}
