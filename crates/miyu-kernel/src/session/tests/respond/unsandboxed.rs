//! 场所会话的沙盒开关（施工 SEC-10，`sandbox.rs`）：桥关掉了沙盒的，不管这一轮谁叫的（群友、判官、定时）派调用都带 `trusted`；
//! 开着的照这一轮谁叫的（施工 SEC-9）。来回都能换，变了才记一条只写 `sandbox` 的 `session.policy_changed`，`by` 是桥；当场生效，
//! 已经交给链的不追溯。造的时候关掉的算数，载入照整份日志算回来，分叉出来的照分叉点那一刻的。

use super::super::executor::*;
use super::super::load::load;
use super::trust::{
    hooked, last_reply, member, responds, says, three_heard, trust, trusted_on_the_next_call,
};
use super::*;
use crate::event::PolicyChanged;
use crate::origin::Schedule;
use crate::session::Trust;

/// 编号是 `n` 的命令：桥报这个会话的沙盒开关 `on`。
fn switch(n: u64, on: bool) -> Input {
    Input::Command(Received {
        id: id(n),
        by: bridge(),
        at: at(n % 60),
        command: Command::SetSandbox { on },
    })
}

/// 换成 `on` 的那一条的 `body`。
fn to(on: bool) -> Body {
    Body::PolicyChanged(Box::new(PolicyChanged {
        sandbox: Some(on),
        ..PolicyChanged::default()
    }))
}

/// 关掉了沙盒、落了盘的会话。
fn unsandboxed(mut logged: Logged) -> Logged {
    logged.handle(switch(40, false));
    logged.handle(stored(logged.last()));
    assert!(!logged.session.sandboxed());
    logged
}

/// 关掉了沙盒的会话里，照 `by` 直接说的一句开的一轮：这一轮算哪种、头一次调用带的 `trusted`。
fn opened_by(by: By) -> (Option<Trust>, (Vec<bool>, Vec<bool>)) {
    let mut logged = unsandboxed(Logged::new());
    logged.handle(says(4, by));
    let seen = hooked(&mut logged);
    let trust = trust(&logged);
    (trust, trusted_on_the_next_call(&mut logged, seen))
}

#[test]
fn every_turn_in_an_unsandboxed_session_is_trusted() {
    let yes = (vec![true], vec![true]);
    assert_eq!(
        opened_by(member()),
        (Some(Trust::Member), yes.clone()),
        "群友叫的照级别，这一轮照旧算群友叫的"
    );
    let schedule = By::Schedule(Schedule {
        schedule: "t1".to_string(),
        looping: None,
        person: true,
        builtin: false,
    });
    assert_eq!(
        opened_by(schedule),
        (Some(Trust::Unprompted), yes.clone()),
        "定时"
    );
    // 判官开的（没写 `direct`）、有一句群友的。
    for (to, direct, was) in [
        (&[2u64][..], false, Trust::Judged),
        (&[4][..], true, Trust::Member),
    ] {
        let mut logged = unsandboxed(three_heard());
        logged.handle(responds(41, to, direct));
        let seen = hooked(&mut logged);
        assert_eq!(trust(&logged), Some(was));
        assert_eq!(trusted_on_the_next_call(&mut logged, seen), yes, "{was:?}");
    }
}

#[test]
fn the_switch_goes_both_ways_and_records_only_changes() {
    let mut logged = Logged::new();
    assert!(logged.session.sandboxed(), "默认开着");
    assert_eq!(
        logged.handle(switch(2, true)),
        [accepted_reply(2, &[])],
        "一样的不记"
    );
    let actions = logged.handle(switch(3, false));
    let events = appended_events(&actions);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].body, to(false));
    assert_eq!((&events[0].by, &events[0].cause), (&bridge(), &Some(id(3))));
    logged.handle(stored(logged.last()));
    assert!(!logged.session.sandboxed());
    assert_eq!(logged.handle(switch(4, false)), [accepted_reply(4, &[])]);
    let actions = logged.handle(switch(5, true));
    assert_eq!(appended_events(&actions)[0].body, to(true), "开回来也记");
    logged.handle(stored(logged.last()));
    assert!(logged.session.sandboxed());
    // 开回来以后群友叫的照 SEC-9 关着。
    logged.handle(says(6, member()));
    let seen = hooked(&mut logged);
    assert_eq!(
        trusted_on_the_next_call(&mut logged, seen),
        (vec![false], vec![false])
    );
}

/// 群友开的一轮，这一步的调用已经交给链，这时桥关掉了沙盒：那一次照交给链时的跑，之后的调用可信；再开回来，之后的又不可信。
#[test]
fn the_switch_takes_effect_from_the_next_call_on() {
    let mut logged = Logged::new();
    logged.handle(says(4, member()));
    let seen = hooked(&mut logged);
    let actions = call_tools(&mut logged.session, seen, &[("read", "{}")]);
    logged.log.extend(appended_events(&actions));
    let reply = last_reply(&logged);
    let actions = logged.handle(stored(logged.last()));
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::GuardTool { trusted: false, .. })),
        "{actions:?}"
    );
    logged.handle(switch(9, false));
    logged.handle(stored(logged.last()));
    let actions = logged.handle(guarded(call(reply, 1), Verdict::Allow));
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::RunTool { trusted: false, .. })),
        "已经交给链的不追溯：{actions:?}"
    );
    logged.handle(done(call(reply, 1), "a"));
    let actions = logged.handle(stored(logged.last()));
    let seen = calls(&actions).remove(0).0.get();
    assert_eq!(
        trusted_on_the_next_call(&mut logged, seen),
        (vec![true], vec![true]),
        "下一次派的照新的"
    );
}

#[test]
fn a_session_created_unsandboxed_counts_and_loading_and_forking_carry_it() {
    let mut created: SessionCreated = serde_json::from_str(CREATED).unwrap();
    created.sandbox = false;
    let (mut session, _) = Session::create(
        session_id(),
        id(0),
        person(),
        at(0),
        created,
        policy(),
        environment("~/src/miyu"),
    );
    session.handle(stored(1));
    assert!(!session.sandboxed(), "造的时候关掉的算数");
    assert_eq!(session.handle(switch(2, false)), [accepted_reply(2, &[])]);

    let logged = unsandboxed(Logged::new());
    let (loaded, _) = load(logged.log.clone());
    assert!(!loaded.sandboxed(), "载入照日志算回来");
    let plan = super::super::fork::fork_plan(&session_id(), &logged.log).unwrap();
    assert!(!plan.sandbox, "分叉照那一刻的");
    let plan = super::super::fork::fork_plan(&session_id(), &Logged::new().log).unwrap();
    assert!(plan.sandbox, "没关过的照开着");
}
