//! 撤到一轮中间以后的请求（施工 UN-2，`internal/blueprint/kernel/history.md`「撤到最近一句」第 7 条）：真内核、出厂的组装。
//! 工具跑着时说了 B、撤回 B、再说 D，这一次请求和工具跑着时直接说 D（从没说过 B）时听到 D 的那一次一字不差：统一的请求的规范
//! 字节、编码成三家接口的字节都一样。撤整轮的照旧（`redo.rs`、`probe.rs` 守着）。

use crate::support::{anthropic_wire, check, responses_wire, sent, stage, wire};
use miyu_kernel::request::Request;
use miyu_kernel::testkit::{Line, Play, Stage};

/// 说「看看」开一轮，她调一次工具；工具跑着时人说了 `words`，结果回来以后的请求听到它。`then` 是她接着说的几句。
fn said_while_the_tool_ran(words: &str, then: &[&str]) -> Stage {
    let mut s = stage();
    let mut lines = vec![Line::calls("我读一下。", &[("read", r#"{"path":"a"}"#)])];
    lines.extend(then.iter().map(|text| Line::says(text)));
    s.model(lines);
    s.tools([Play::done("A").held()]);
    s.say("看看");
    s.say(words);
    let running = s.ran().last().expect("调了工具").0;
    s.release_tool(running);
    s
}

/// 两次请求各编成统一的规范字节、三家接口的字节。
fn bytes(request: &Request) -> [String; 4] {
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("是 UTF-8");
    [
        text(request.canonical_bytes()),
        text(wire(request).body),
        text(anthropic_wire(request).body),
        text(responses_wire(request).body),
    ]
}

#[test]
fn after_undoing_the_words_said_mid_turn_she_is_asked_as_if_they_were_never_said() {
    let mut undone = said_while_the_tool_ran("再看看 b", &["好了。", "换个话题好。"]);
    undone.undo();
    undone.say("换个话题");
    let never = said_while_the_tool_ran("换个话题", &["换个话题好。"]);
    let asked = |s: &Stage| s.requests().last().expect("请求过").1.clone();
    assert_eq!(bytes(&asked(&undone)), bytes(&asked(&never)));
    if let Err(why) = check(&sent(&undone)) {
        panic!("{why}");
    }
}
