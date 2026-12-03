//! 场景：撤到最近一句（施工 UN-2，`internal/blueprint/kernel/history.md`「撤到最近一句」）。一轮里工具跑着时又说的一句被
//! 下一次请求听到了：`/undo` 先只撤这一句和她听到它以后的，开头那句、它前面的调用和结果留着；再 `/undo` 撤整轮；恢复一次
//! 一次地放回。一次请求一起带上的几句算一句；那一句以后压过的跟着撤（先读回日志）；撤整轮的那一条和以前一个字节不差；
//! 撤到一轮中间以后接着说，请求和那一句从没说过时一样。

use super::compaction::{compacting, line};
use super::reports::last_request;
use super::*;
use crate::event::TurnReverted;

/// 说「看看」开一轮，她调一次工具；工具跑着时又说了 `more` 里的几句，结果回来以后下一次请求一起听到，她说完这一轮。
fn said_while_the_tool_ran(mut s: Stage, more: &[&str]) -> Stage {
    s.model([
        Line::calls("我读一下。", &[("read", r#"{"path":"a"}"#)]),
        Line::says("好了。"),
    ]);
    s.tools([Play::done("A").held()]);
    s.say("看看");
    for words in more {
        s.say(words);
    }
    let running = s.ran().last().unwrap().0;
    s.release_tool(running);
    s
}

/// 最后一条撤销。
fn last_revert(s: &Stage) -> TurnReverted {
    s.log()
        .iter()
        .rev()
        .find_map(|event| match &event.body {
            Body::TurnReverted(reverted) => Some(reverted.clone()),
            _ => None,
        })
        .expect("撤过")
}

/// 撤掉回合 3 里从 `from` 起的一截，跟着撤 `messages` 那几句。
fn cut(from: u64, messages: &[u64]) -> TurnReverted {
    TurnReverted {
        turns: vec![TurnId::new(seq(3))],
        from: Some(seq(from)),
        messages: seqs(messages),
    }
}

#[test]
fn undo_takes_back_the_words_said_mid_turn_first_then_the_whole_turn() {
    let mut s = said_while_the_tool_ran(stage(), &["再看看 b"]);
    assert_eq!(
        story(&s)[5..],
        [
            "6 message.assistant model t3",
            "7 model.called:ok kernel t3",
            "8 message.user person t3",
            "9 tool.result:ok tool call_6_1 t3",
            "10 message.assistant model t3",
            "11 model.called:ok kernel t3",
            "12 turn.ended:completed kernel t3",
        ],
        "工具跑着时说的那句带着这一轮的编号，结果回来以后的请求听到了它"
    );
    let first = s.undo();
    assert_eq!(
        s.outcome(&first),
        Some(&Outcome::Accepted {
            events: seqs(&[13])
        })
    );
    assert_eq!(
        last_revert(&s),
        cut(10, &[8]),
        "只撤那一句和她听到它以后的：回答、请求、收尾；开头那句、调用和结果留着"
    );
    // 崩了重新载入：照日志认出撤到了一轮中间，接着撤是整轮。
    s.crash();
    let second = s.undo();
    assert_eq!(
        s.outcome(&second),
        Some(&Outcome::Accepted {
            events: seqs(&[14])
        })
    );
    assert_eq!(
        last_revert(&s),
        TurnReverted::whole(vec![TurnId::new(seq(3))]),
        "再撤就是整轮"
    );
    let Body::TurnReverted(whole) = &s.log()[13].body else {
        panic!("14 是撤销");
    };
    assert_eq!(
        serde_json::to_string(whole).unwrap(),
        r#"{"turns":[3]}"#,
        "撤整轮的那一条和以前一个字节不差"
    );
    // 一次一次地恢复：先回来整轮（那一句照旧撤着），再回来那一句。
    let back = s.unrevert();
    assert!(matches!(s.outcome(&back), Some(Outcome::Accepted { .. })));
    assert_eq!(
        s.log()[14].body,
        Body::TurnUnreverted(TurnReverted::whole(vec![TurnId::new(seq(3))]).undone())
    );
    s.unrevert();
    assert_eq!(
        s.log()[15].body,
        Body::TurnUnreverted(cut(10, &[8]).undone())
    );
    let nothing = s.unrevert();
    assert_eq!(
        s.outcome(&nothing),
        Some(&Outcome::rejected(Reason::NothingToUnrevert))
    );
}

#[test]
fn after_undoing_the_words_the_next_request_is_as_if_they_were_never_said() {
    let mut s = said_while_the_tool_ran(stage(), &["再看看 b"]);
    s.undo();
    s.model([Line::says("嗯。")]);
    s.say("换个话题");
    let undone = last_request(&s);
    // 同样的一轮，那一句没说：工具结果回来以后她说完，再说「换个话题」。
    let mut never = stage();
    never.model([
        Line::calls("我读一下。", &[("read", r#"{"path":"a"}"#)]),
        Line::says("好了。"),
        Line::says("嗯。"),
    ]);
    never.tools([Play::done("A")]);
    never.say("看看");
    never.say("换个话题");
    let never = last_request(&never);
    let kinds = |listed: &str| -> Vec<String> {
        listed
            .lines()
            .map(|line| {
                line.split_once(' ')
                    .map_or(line, |(_, kind)| kind)
                    .to_string()
            })
            .collect()
    };
    assert!(
        !undone.contains("\n8 message.user\n") && !undone.contains("\n10 message.assistant\n"),
        "撤掉的那一句和听到它以后的回答都不在请求里：{undone}"
    );
    assert!(
        undone.contains("\n9 tool.result\n"),
        "调用的结果留着：{undone}"
    );
    // 从没说过时那一轮多一条回答、它的请求、一条收尾；撤到中间的没有收尾（不另画「已中断」），回答也撤了。
    let mut expected = kinds(&never);
    let ended = expected
        .iter()
        .position(|kind| kind == "message.assistant")
        .and_then(|first| {
            expected[first + 1..]
                .iter()
                .position(|kind| kind == "message.assistant")
                .map(|k| first + 1 + k)
        })
        .expect("从没说过的那一轮有第二条回答");
    expected.drain(ended..ended + 3);
    assert_eq!(kinds(&undone), expected, "{undone}\n---\n{never}");
}

#[test]
fn words_heard_by_one_request_come_back_together() {
    let mut s = said_while_the_tool_ran(stage(), &["再看看 b", "还有 c"]);
    s.undo();
    assert_eq!(
        last_revert(&s),
        cut(11, &[8, 9]),
        "一次请求一起带上的两句算一句，一次撤回"
    );
}

#[test]
fn a_turn_compacted_midway_is_read_back_before_the_words_are_found() {
    // 后台提前压的一次在这一轮里落了地（替代到 5，那一句以前）：检查点在这一轮里，先读回日志、照留着一切的那一份找；压缩没听到
    // 那一句，留着。听到了那一句的压缩跟着撤，见 `history/tests/point.rs`。
    let mut s = compacting(None);
    line(&mut s, 100);
    s.model([
        Line::calls("", &[("read", "{}")]),
        Line::says("S1"),
        Line::says("看完了。").reports(10),
    ]);
    s.tools([Play::Done("lib.rs".to_string()).held()]);
    s.say("看看");
    s.say("还有 b");
    let running = s.ran().last().unwrap().0;
    s.release_tool(running);
    let undo = s.undo();
    assert_eq!(s.read_backs().len(), 1, "检查点在这一轮里：先读回日志");
    assert!(matches!(s.outcome(&undo), Some(Outcome::Accepted { .. })));
    assert_eq!(last_revert(&s), cut(14, &[8]));
    s.model([Line::says("嗯。")]);
    s.say("换个话题");
    let request = last_request(&s);
    assert!(!request.contains("\n8 message.user\n"), "{request}");
    assert!(request.contains("\n9 tool.result\n"), "{request}");
}

#[test]
fn a_turn_without_words_said_mid_turn_is_undone_whole_as_before() {
    let mut s = stage();
    s.model([Line::says("好")]);
    s.say("hi");
    s.undo();
    assert_eq!(
        last_revert(&s),
        TurnReverted::whole(vec![TurnId::new(seq(3))])
    );
}

#[test]
fn an_old_line_without_from_reads_as_a_whole_turn_undo() {
    let old: TurnReverted = serde_json::from_str(r#"{"turns":[3,10]}"#).unwrap();
    assert_eq!(
        old,
        TurnReverted::whole(vec![TurnId::new(seq(3)), TurnId::new(seq(10))])
    );
}

#[test]
fn redo_says_again_the_words_said_mid_turn() {
    // 重做也撤到最近一句（施工 UN-2）：只撤那一截、只重发那一句，由它开新的一轮；开这一轮的那一句、调用和结果留着。
    let mut s = said_while_the_tool_ran(stage(), &["顺便看看 b"]);
    s.model([Line::says("重新看完了。")]);
    let id = s.redo(None);
    assert_eq!(
        s.outcome(&id),
        Some(&Outcome::Accepted {
            events: seqs(&[13, 14])
        })
    );
    assert_eq!(last_revert(&s), cut(10, &[8]));
    let blocks = |n: usize| match &s.log()[n - 1].body {
        Body::MessageUser(message) => message.blocks.clone(),
        body => panic!("第 {n} 条应该是 message.user：{body:?}"),
    };
    assert_eq!(blocks(14), blocks(8), "重发的是那一句");
    assert!(
        matches!(&s.log()[14].body, Body::TurnStarted(started) if started.trigger == Some(seq(14))),
        "由重发的那一句开新的一轮：{:#?}",
        story(&s)
    );
}
