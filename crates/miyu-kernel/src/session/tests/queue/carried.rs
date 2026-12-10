//! 退回带上了、还没回字的一句（施工 WD-10，`session/withdraw.rs`）：工具在跑时说的一句被下一次请求带上，那一次一个字都还没回，
//! `session.withdraw` 照样退得回，撤掉那一次、落了盘照没有它的有效历史重发；回了字的、出错以后等着重发的拒 `already_heard`；
//! 增量和退回撞上时照内核处理的先后，只有一样发生。

use super::super::compact::rejected_reply;
use super::*;
use crate::accumulate::{Delta, Kind};
use crate::event::{CallResult, ErrorClass};

/// 她调了一次工具，工具在跑时你说了 8 号「只看 .rs」，结果是 9 号，带上 8 号的请求 9 号交给了执行器、还没发出去。
fn carried() -> Session {
    let mut session = asking();
    call_tools(&mut session, 5, &[("read", "{}")]);
    allowing(&mut session, stored(7));
    allowing(&mut session, send(2, "只看 .rs"));
    allowing(&mut session, done(call(6, 1), "a"));
    let calls = calls(&allowing(&mut session, stored(9)));
    assert!(calls[0].1.contains("8 message.user"), "带上了：{calls:?}");
    session
}

/// 第 `seen` 号请求说的头一段：一块正文开了头。
fn first_word(seen: u64) -> Input {
    let start = Delta::Start {
        index: 0,
        kind: Kind::Text,
    };
    delta(seen, 41, start)
}

#[test]
fn a_carried_word_is_withdrawn_and_the_request_sent_again_without_it() {
    let mut session = carried();
    allowing(&mut session, sent(9));
    let actions = allowing(&mut session, withdraw(3, Some(8)));
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[10, 11]), "退回、撤掉的那次请求");
    assert_eq!(withdrawn(&events[0]).messages, seqs(&[8]));
    assert_eq!(
        (events[0].by.clone(), events[0].cause.clone()),
        (person(), Some(id(3)))
    );
    let called = called_of(&events[1]);
    assert_eq!(
        (called.seen, &called.result, called.usage),
        (seq(9), &CallResult::Superseded, None),
        "照撤掉重发记，没有用量"
    );
    assert_eq!(events[1].cause, Some(id(3)), "撤掉它的是这次退回");
    assert_eq!(
        actions.last(),
        Some(&Action::CancelModel { seen: seq(9) }),
        "叫执行器别再发，排在追加后面"
    );
    // 落了盘：回应只附那条退回；照有效历史重发，那句话不在里面，工具的结果照带。
    let actions = allowing(&mut session, stored(11));
    assert!(actions.contains(&accepted_reply(3, &[10])), "{actions:?}");
    let calls = calls(&actions);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, seq(11));
    assert!(!calls[0].1.contains("8 message.user"), "{calls:?}");
    assert!(calls[0].1.contains("9 tool.result"), "{calls:?}");
    // 撤掉的那一次迟到的增量、说完了都不理；重发的说完了结束这一轮，不为退回的那句接着开。
    assert!(session.handle(first_word(9)).is_empty());
    assert!(session.handle(ended(9)).is_empty());
    let events = appended_events(&answer(&mut session, 11, "好"));
    assert_eq!(
        reason_of(events.last().expect("结束了")),
        &EndReason::Completed
    );
}

#[test]
fn once_she_has_started_answering_it_is_already_heard() {
    let mut session = carried();
    allowing(&mut session, sent(9));
    // 正文的开始扣着不推（施工 BT-1），可增量已经到了：算回了字。
    session.handle(first_word(9));
    assert_eq!(
        session.handle(withdraw(3, Some(8))),
        vec![rejected_reply(3, Reason::AlreadyHeard)]
    );
    // 没写哪一条：没有排着的，也没有带上了还没回字的。
    assert_eq!(
        session.handle(withdraw(4, None)),
        vec![rejected_reply(4, Reason::NothingQueued)]
    );
}

/// 头一段和退回几乎同时到：先处理的那一样算，另一样不发生。
#[test]
fn the_first_word_and_the_withdrawal_race_in_the_order_handled() {
    // 头一段先到：退不回，那一次照常说完，带着那句话。
    let mut session = carried();
    allowing(&mut session, sent(9));
    session.handle(first_word(9));
    assert_eq!(
        session.handle(withdraw(3, Some(8))),
        vec![rejected_reply(3, Reason::AlreadyHeard)]
    );
    let events = appended_events(&answer_from(&mut session, 9, 1, "好"));
    assert_eq!(called_of(&events[1]).result, CallResult::Ok);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event.body, Body::MessageWithdrawn(_)))
    );

    // 退回先到：撤掉了，后到的头一段不理，回复里没有它。
    let mut session = carried();
    allowing(&mut session, sent(9));
    assert_eq!(
        appended(&allowing(&mut session, withdraw(3, Some(8)))),
        seqs(&[10, 11])
    );
    assert!(session.handle(first_word(9)).is_empty(), "撤掉的那一次不理");
    allowing(&mut session, stored(11));
    let events = appended_events(&answer(&mut session, 11, "好"));
    assert_eq!(called_of(&events[1]).seen, seq(11), "回复的是重发的那一次");
}

/// 一次请求一起带上的几句一句一句退：退了一句，重发的照带着剩下的；不写哪一条的退最新的一句。
#[test]
fn words_carried_together_are_withdrawn_one_at_a_time() {
    let mut session = asking();
    call_tools(&mut session, 5, &[("read", "{}")]);
    allowing(&mut session, stored(7));
    allowing(&mut session, send(2, "一"));
    allowing(&mut session, send(3, "二"));
    allowing(&mut session, done(call(6, 1), "a"));
    let calls = calls(&allowing(&mut session, stored(10)));
    assert!(calls[0].1.contains("8 message.user") && calls[0].1.contains("9 message.user"));
    let actions = allowing(&mut session, withdraw(4, None));
    assert_eq!(
        withdrawn(&appended_events(&actions)[0]).messages,
        seqs(&[9])
    );
    let calls = calls_of(allowing(&mut session, stored(12)));
    assert!(calls[0].1.contains("8 message.user") && !calls[0].1.contains("9 message.user"));
    // 重发的那一次也还没回字：剩下那句照样退得回。
    let actions = allowing(&mut session, withdraw(5, Some(8)));
    assert_eq!(appended(&actions), seqs(&[13, 14]));
    let calls = calls_of(allowing(&mut session, stored(14)));
    assert!(!calls[0].1.contains("8 message.user"), "{calls:?}");
}

fn calls_of(actions: Vec<Action>) -> Vec<(Seq, String)> {
    calls(&actions)
}

/// 带上它的请求出错了，等着重发时没有在等的请求，退不回；重发的那一次还没回字时退得回。
#[test]
fn only_the_request_in_flight_can_be_withdrawn_from() {
    let mut session = carried();
    allowing(&mut session, sent(9));
    allowing(
        &mut session,
        failed(9, ErrorClass::Retryable, "connection reset"),
    );
    allowing(&mut session, stored(10));
    assert_eq!(
        session.handle(withdraw(3, Some(8))),
        vec![rejected_reply(3, Reason::AlreadyHeard)]
    );
    let actions = session.handle(Input::Woke {
        at: at(52),
        seen: seq(9),
    });
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::CallModel { seen, .. } if *seen == seq(10))),
        "{actions:?}"
    );
    let actions = allowing(&mut session, withdraw(4, Some(8)));
    assert_eq!(appended(&actions), seqs(&[11, 12]));
    let calls = calls_of(allowing(&mut session, stored(12)));
    assert!(!calls[0].1.contains("8 message.user"), "{calls:?}");
}

/// 开这一轮的那一句、急着插话跳过了调用的那一句退不回：前一句不是排进来的，后一句这一轮里有因为它才有的事。
#[test]
fn the_opening_words_and_words_that_changed_the_turn_stay() {
    let mut session = carried();
    assert_eq!(
        session.handle(withdraw(3, Some(2))),
        vec![rejected_reply(3, Reason::AlreadyHeard)]
    );
    // 急着插话：还没跑的那件调用跳过了，结果（9 号）的 `cause` 是这句话（8 号）。
    let mut session = asking();
    call_tools(&mut session, 5, &[("write", "{}"), ("read", "{}")]);
    allowing(&mut session, stored(7));
    assert_eq!(
        appended(&allowing(&mut session, urgent(2, "等等，先别往下做"))),
        seqs(&[8, 9])
    );
    allowing(&mut session, done(call(6, 1), "ok"));
    let calls = calls(&allowing(&mut session, stored(10)));
    assert!(calls[0].1.contains("8 message.user"), "带上它发了请求");
    assert_eq!(
        session.handle(withdraw(3, Some(8))),
        vec![rejected_reply(3, Reason::AlreadyHeard)]
    );
}
