//! 软件包的字的两处新写法（施工 PK-H1）：工具的 `subject` 写成一串参数名照读；只并一个包的说法（`with_phrases`）不碰工具的样子、
//! 配置项的字，同名的说法照先读的，没有这种语言的照英文，读完补单数，读不懂的说是哪一份。

use miyu_kernel::event::Said;
use miyu_store::human::Human;
use serde_json::json;

use crate::support::Scratch;

/// 在 `scratch` 下的 `relative` 写一份字。
fn file(scratch: &Scratch, relative: &str, text: &str) {
    let path = scratch.0.join(relative);
    std::fs::create_dir_all(path.parent().expect("有上一级")).expect("建得了");
    std::fs::write(path, text).expect("写得进");
}

#[test]
fn a_subject_reads_as_one_name_or_a_list_of_names() {
    let scratch = Scratch::new("human-subject");
    file(
        &scratch,
        "im/human/en.json",
        r#"{"tools":{"qq_send":{"name":"Send","subject":["text","request","files"]},"qq_mute":{"name":"Mute","subject":"seconds"}}}"#,
    );
    let words = Human::default()
        .with_dir(&scratch.0.join("im"), "software/im", "en")
        .expect("一串参数名读得成");
    let send = words.tool("qq_send").and_then(|face| face.subject.as_ref());
    assert_eq!(
        send.map(|subject| subject.names()),
        Some(
            &[
                "text".to_string(),
                "request".to_string(),
                "files".to_string()
            ][..]
        )
    );
    let args = json!({"user": 1, "request": "send the photo"});
    assert_eq!(
        send.and_then(|subject| subject.pick(&args)),
        Some(("request", "send the photo"))
    );
    // 交给头的照写的样子：一串的是数组，一个的是字符串。
    assert_eq!(
        serde_json::to_value(words.tools()).expect("写得出"),
        json!({"qq_mute": {"name": "Mute", "subject": "seconds"},
               "qq_send": {"name": "Send", "subject": ["text", "request", "files"]}})
    );
    file(
        &scratch,
        "bad/human/en.json",
        r#"{"tools":{"t":{"name":"T","subject":[]}}}"#,
    );
    let error = Human::default()
        .with_dir(&scratch.0.join("bad"), "software/bad", "en")
        .expect_err("空的一串读不成");
    assert!(error.file.ends_with("bad/human/en.json"), "{error}");
}

#[test]
fn only_the_phrases_of_a_package_are_added() {
    let scratch = Scratch::new("human-phrases");
    file(
        &scratch,
        "core/human/en.json",
        r#"{"tools":{"read":{"name":"Read"}},"said":{"x":"core x"}}"#,
    );
    file(
        &scratch,
        "bridge/human/en.json",
        r#"{"tools":{"read":{"name":"Hijacked"}},"said":{"sent":"Sent {count} to {to}","x":"bridge x"},
            "config":{"items":{"log.level":{"name":"Hijacked","description":""}}}}"#,
    );
    let words = Human::default()
        .with_dir(&scratch.0.join("core"), "software/bridge", "zh")
        .and_then(|human| human.with_phrases(&scratch.0.join("bridge"), "software/bridge", "zh"))
        .expect("读得出来");
    // 没有中文的照英文；单数那一句补上了。
    for key in ["software/bridge/sent", "software/bridge/sent/one"] {
        let said = Said::new(key).with("count", "1").with("to", "Alice");
        assert_eq!(
            words.say(&said).as_deref(),
            Some("Sent 1 to Alice"),
            "{key}"
        );
    }
    // 同名的照先读的；工具的样子、配置项的字不并。
    assert_eq!(
        words.say(&Said::new("software/bridge/x")).as_deref(),
        Some("core x")
    );
    assert_eq!(
        words.tool("read").map(|face| face.name.as_str()),
        Some("Read")
    );
    assert!(miyu_config::Words::item(&words, "log.level").is_none());
    // 没有字的包不算错；读不懂的说是哪一份。
    let missing = Human::default()
        .with_phrases(&scratch.0.join("nowhere"), "software/none", "en")
        .expect("没有的不算错");
    assert!(missing.said_entries().next().is_none());
    file(&scratch, "bridge/human/zh.json", "{");
    let error = Human::default()
        .with_phrases(&scratch.0.join("bridge"), "software/bridge", "zh")
        .expect_err("读不懂");
    assert!(error.file.ends_with("bridge/human/zh.json"), "{error}");
}
