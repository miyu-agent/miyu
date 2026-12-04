//! 退回带上了、还没回字的一句以后的请求（施工 WD-10）：真内核、出厂的组装。工具跑着时说了 B，结果回来以后的请求带上 B、一个字都
//! 还没回，这时退回 B：撤掉那一次重发，重发的这一次和工具跑着时什么都没说（从没说过 B）时结果回来以后的那一次一字不差，统一的
//! 请求的规范字节、编码成三家接口的字节都一样。之后崩了再载入、`/undo` 撤整轮再说一句，两边照样一字不差。

use crate::support::{anthropic_wire, check, responses_wire, sent, stage, wire};
use miyu_kernel::event::{Body, CallResult};
use miyu_kernel::request::Request;
use miyu_kernel::testkit::{Line, Play, Stage};

/// 说「看看」开一轮，她调一次工具；工具跑着时人说了 `words`（没有的不说），结果回来以后的请求听到它。`then` 是她接着说的几句。
fn said_while_the_tool_ran(words: Option<&str>, then: &[Line]) -> Stage {
    let mut s = stage();
    let mut lines = vec![Line::calls("我读一下。", &[("read", r#"{"path":"a"}"#)])];
    lines.extend(then.iter().cloned());
    s.model(lines);
    s.tools([Play::done("A").held()]);
    s.say("看看");
    if let Some(words) = words {
        s.say(words);
    }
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

fn asked(s: &Stage) -> Request {
    s.requests().last().expect("请求过").1.clone()
}

/// 人说的 `words` 那一句的序号。
fn said(s: &Stage, words: &str) -> miyu_kernel::id::Seq {
    s.log()
        .iter()
        .find(|event| match &event.body {
            Body::MessageUser(message) => message.text() == words,
            _ => false,
        })
        .expect("说过")
        .seq
}

#[test]
fn after_withdrawing_a_carried_word_she_is_asked_as_if_it_was_never_said() {
    // 带上 B 的那一次一个字都没回就停着；退回以后重发的那一次说「好了。」。
    let silent = Line::says("").held();
    let mut withdrawn = said_while_the_tool_ran(Some("再看看 b"), &[silent, Line::says("好了。")]);
    let carried = asked(&withdrawn);
    let b = said(&withdrawn, "再看看 b");
    withdrawn.withdraw(Some(b));
    let never = said_while_the_tool_ran(None, &[Line::says("好了。")]);
    assert_ne!(
        bytes(&carried),
        bytes(&asked(&never)),
        "带上 B 的那一次不一样"
    );
    let resent = &withdrawn.requests()[withdrawn.requests().len() - 1].1;
    assert_eq!(bytes(resent), bytes(&asked(&never)));
    let calls = withdrawn.model_calls();
    assert!(
        calls
            .iter()
            .any(|called| called.result == CallResult::Superseded),
        "撤掉了带上 B 的那一次"
    );
    if let Err(why) = check(&sent(&withdrawn)) {
        panic!("{why}");
    }

    // 崩了再载入、撤掉这一轮再说一句：两边照样一字不差。
    let mut never = never;
    withdrawn.crash();
    for s in [&mut withdrawn, &mut never] {
        s.model([Line::says("换个话题好。")]);
        s.undo();
        s.say("换个话题");
    }
    assert_eq!(bytes(&asked(&withdrawn)), bytes(&asked(&never)));
    if let Err(why) = check(&sent(&withdrawn)) {
        panic!("{why}");
    }
}
