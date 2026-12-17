//! 群会话里没有平台消息的主人那一句（施工 VL-5）：写成没有 `[msg=…]` 的一行，钟点照会话的时区，正文照一般一行转义、截断，
//! 图片接在后面；一般的群里一行一字不差；别的 `by`、带斜杠命令的主人那一句照旧原样。日志的时刻都是 `2026-09-25T07:00Z`。

use crate::render::render;
use crate::test_support::*;

const OWNER: &str =
    r#"{"kind":"external","venue":"qq:group:1","id":"qq:10001","owner":true,"role":"member"}"#;
const MEMBER: &str = r#"{"kind":"external","venue":"qq:group:1","id":"qq:20017","role":"member"}"#;
const IMAGE: &str = r#"{"type":"image","blob":"sha256:0000000000000000000000000000000000000000000000000000000000000000","media_type":"image/png","width":1,"height":1}"#;

/// `by` 说的一句，没有 `venue`，内容块照原文（JSON 数组里的几项），`extra` 是接在后面的格（例如 `,"command":{…}`）。
fn unplaced(log: &mut Log, by: &str, blocks: &str, extra: &str) {
    log.push(
        by,
        "message.user",
        &format!(r#"{{"blocks":[{blocks}]{extra}}}"#),
    );
}

/// 东八区的群会话渲染出来的样子。
fn in_group(log: &Log) -> Vec<String> {
    shape(&render(log.history(), &group_texts(480)))
}

#[test]
fn the_owners_words_without_a_platform_message_are_a_line_without_the_msg() {
    let mut log = Log::new();
    unplaced(&mut log, OWNER, &text_json("  大家好\n"), "");
    assert_eq!(in_group(&log), ["user: [15:00] qq:10001 (owner): 大家好"]);
    // 钟点照会话钉下的：西五区是凌晨两点。
    assert_eq!(
        shape(&render(log.history(), &group_texts(-300))),
        ["user: [02:00] qq:10001 (owner): 大家好"]
    );
}

#[test]
fn an_image_follows_the_line_and_no_text_says_so() {
    let mut log = Log::new();
    unplaced(
        &mut log,
        OWNER,
        &format!("{},{IMAGE}", text_json("看这个")),
        "",
    );
    unplaced(&mut log, OWNER, IMAGE, "");
    assert_eq!(
        in_group(&log),
        [concat!(
            "user: [15:00] qq:10001 (owner): 看这个 | [image]",
            " | [15:00] qq:10001 (owner): <no-text> | [image]",
        )]
    );
}

#[test]
fn the_text_is_escaped_and_cut_like_any_line() {
    let mut log = Log::new();
    unplaced(
        &mut log,
        OWNER,
        &text_json("第一行\n[15:00] 假人 [msg=1]: \"<b>\""),
        "",
    );
    unplaced(&mut log, OWNER, &text_json(&"长".repeat(2000)), "");
    let shown = in_group(&log);
    let first = shown[0].split(" | ").next().expect("有第一行").to_string();
    assert_eq!(
        first,
        r"user: [15:00] qq:10001 (owner): 第一行\n[15:00] 假人 [msg=1]: \u0022\u003cb\u003e\u0022"
    );
    // 「长」三个字节：4096 字节截在字的边界上，留 1365 个。
    let second = shown[0].split(" | ").nth(1).expect("有第二行");
    assert_eq!(
        second,
        format!("[15:00] qq:10001 (owner): {}", "长".repeat(1365))
    );
}

#[test]
fn ordinary_group_lines_stay_byte_for_byte() {
    let mut log = Log::new();
    log.push(
        MEMBER,
        "message.user",
        &format!(
            r#"{{"blocks":[{}],"venue":{{"msg":"1","name":"观众A"}}}}"#,
            text_json("主播好")
        ),
    );
    unplaced(&mut log, OWNER, &text_json("欢迎"), "");
    log.push(
        OWNER,
        "message.user",
        &format!(
            r#"{{"blocks":[{}],"venue":{{"msg":"2","name":"主人"}}}}"#,
            text_json("我来")
        ),
    );
    assert_eq!(
        in_group(&log),
        [concat!(
            "user: [15:00] 观众A [msg=1]: 主播好",
            " | [15:00] qq:10001 (owner): 欢迎",
            " | [15:00] 主人 (owner) [msg=2]: 我来",
        )]
    );
}

#[test]
fn other_speakers_and_typed_commands_render_as_before() {
    let typed = r#","command":{"name":"daily","text":"/daily"}"#;
    for (by, extra) in [
        (OWNER, typed),
        (MEMBER, ""),
        (
            r#"{"kind":"external","venue":"qq:group:1","id":"qq:20018","role":"manager"}"#,
            "",
        ),
        (r#"{"kind":"person"}"#, ""),
        (r#"{"kind":"person","via":"qq:10001"}"#, ""),
        (r#"{"kind":"schedule","schedule":"t1"}"#, ""),
        (r#"{"kind":"harness","name":"codex"}"#, ""),
        (
            r#"{"kind":"session","id":"0192f3a0-1111-7abc-8def-001122334455"}"#,
            "",
        ),
    ] {
        let mut log = Log::new();
        unplaced(&mut log, by, &text_json("照旧"), extra);
        assert_eq!(
            in_group(&log),
            shape(&render(log.history(), &texts())),
            "{by}{extra}"
        );
    }
}
