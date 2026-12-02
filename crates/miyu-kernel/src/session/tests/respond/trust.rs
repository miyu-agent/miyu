//! 这一轮是谁叫的（施工 SEC-9，`trust.rs`）：触发的全是可信的人（主人本人、桥报了可信的）、直接叫她的，派调用带 `trusted`；
//! 有一句不可信的、判官和看一眼开的（没写 `direct`）、没有人叫的不带。中途排进队、并进来不可信的，这一轮从那一刻起不带，交给链
//! 时记下的照旧；接着开的一轮照带过去的几句算。

use super::super::executor::*;
use super::*;
use crate::id::{ExternalId, VenueId};
use crate::origin::{External, Role, Schedule};
use crate::session::Trust;

/// 群里的 `n` 号人：`owner` 是对应表认出的主人，`trusted` 是桥报了可信的，`role` 是桥报的身份。
pub(super) fn someone(n: u32, owner: bool, trusted: bool, role: Option<Role>) -> By {
    By::External(External {
        venue: VenueId::parse("qq:group:1").unwrap(),
        id: ExternalId::parse(&format!("qq:{n}")).unwrap(),
        owner,
        role,
        trusted,
    })
}

/// 群里的主人。
pub(super) fn owner() -> By {
    someone(1, true, false, None)
}

/// 桥报了可信的白名单成员。
pub(super) fn vouched() -> By {
    someone(2, false, true, None)
}

/// 群友。
pub(super) fn member() -> By {
    someone(3, false, false, None)
}

/// 编号是 `n` 的命令：`by` 说的一句旁听。
fn heard(n: u64, by: By) -> Input {
    let Input::Command(mut received) = overheard(n) else {
        unreachable!();
    };
    received.by = by;
    Input::Command(received)
}

/// 编号是 `n` 的命令：`by` 直接说的一句（闲着的开一轮，跑着的排进队）。
pub(super) fn says(n: u64, by: By) -> Input {
    let Input::Command(mut received) = send(n, "跑一下") else {
        unreachable!();
    };
    received.by = by;
    Input::Command(received)
}

/// 编号是 `n` 的命令：桥照 `to` 开一轮（跑着的并进去），`direct` 是担保这几条都是直接叫她的。
pub(super) fn responds(n: u64, to: &[u64], direct: bool) -> Input {
    let Input::Command(mut received) = respond(n, to) else {
        unreachable!();
    };
    if let Command::Respond { direct: was, .. } = &mut received.command {
        *was = direct;
    }
    Input::Command(received)
}

/// 最后一个回合开头的挂接点跑完、落了盘，交回请求的 `seen`。
pub(super) fn hooked(logged: &mut Logged) -> u64 {
    logged.handle(stored(logged.last()));
    let turn = logged
        .log
        .iter()
        .rev()
        .find(|event| matches!(event.body, Body::TurnStarted(_)))
        .map(|event| TurnId::new(event.seq))
        .unwrap();
    let actions = logged.handle(hooks_done(turn, Vec::new()));
    calls(&actions).remove(0).0.get()
}

/// 请求 `seen` 调了一件 `read`，说完了，回复落了盘，链都放行：交回交给链、派去跑时各带的 `trusted`。
pub(super) fn trusted_on_the_next_call(logged: &mut Logged, seen: u64) -> (Vec<bool>, Vec<bool>) {
    let actions = call_tools(&mut logged.session, seen, &[("read", "{}")]);
    logged.log.extend(appended_events(&actions));
    let actions = logged.allowing(stored(logged.last()));
    let guarded = actions.iter().filter_map(|action| match action {
        Action::GuardTool { trusted, .. } => Some(*trusted),
        _ => None,
    });
    let ran = actions.iter().filter_map(|action| match action {
        Action::RunTool { trusted, .. } => Some(*trusted),
        _ => None,
    });
    (guarded.collect(), ran.collect())
}

/// 正在跑的这一轮算哪种。
pub(super) fn trust(logged: &Logged) -> Option<Trust> {
    logged.session.trust().map(|(_, trust)| trust)
}

/// 最后一条回复的序号：调用编号照它编。
pub(super) fn last_reply(logged: &Logged) -> u64 {
    logged
        .log
        .iter()
        .rev()
        .find(|event| event.body.kind() == "message.assistant")
        .unwrap()
        .seq
        .get()
}

/// 落了盘的会话，旁听记下了主人、可信的、群友各一句（第 2、3、4 条）。
pub(super) fn three_heard() -> Logged {
    let mut logged = Logged::new();
    logged.handle(heard(1, owner()));
    logged.handle(heard(2, vouched()));
    logged.handle(heard(3, member()));
    logged.handle(stored(logged.last()));
    logged
}

/// 照 `to`、`direct` 开的一轮：这一轮算哪种、头一次调用带的 `trusted`（交给链的、派去跑的）。
fn opened_by_respond(to: &[u64], direct: bool) -> (Option<Trust>, (Vec<bool>, Vec<bool>)) {
    let mut logged = three_heard();
    logged.handle(responds(5, to, direct));
    let seen = hooked(&mut logged);
    let trust = trust(&logged);
    (trust, trusted_on_the_next_call(&mut logged, seen))
}

/// 照 `by` 直接说的一句开的一轮：同上。
fn opened_by(by: By) -> (Option<Trust>, (Vec<bool>, Vec<bool>)) {
    let mut logged = Logged::new();
    logged.handle(says(4, by));
    let seen = hooked(&mut logged);
    let trust = trust(&logged);
    (trust, trusted_on_the_next_call(&mut logged, seen))
}

#[test]
fn a_turn_opened_by_the_owner_or_whom_the_bridge_vouches_for_is_trusted() {
    let yes = (vec![true], vec![true]);
    assert_eq!(opened_by(owner()), (Some(Trust::Owner), yes.clone()));
    assert_eq!(
        opened_by(person()),
        (Some(Trust::Owner), yes.clone()),
        "本机的人"
    );
    assert_eq!(opened_by(vouched()), (Some(Trust::Trusted), yes));
}

#[test]
fn a_member_a_manager_or_a_schedule_opens_an_untrusted_turn() {
    let no = (vec![false], vec![false]);
    assert_eq!(opened_by(member()), (Some(Trust::Member), no.clone()));
    let manager = someone(4, false, false, Some(Role::Manager));
    assert_eq!(
        opened_by(manager),
        (Some(Trust::Member), no.clone()),
        "群里管理的人不算"
    );
    let schedule = By::Schedule(Schedule {
        schedule: "t1".to_string(),
        looping: None,
        person: true,
        builtin: false,
    });
    assert_eq!(opened_by(schedule), (Some(Trust::Unprompted), no));
}

#[test]
fn a_respond_counts_only_when_every_one_is_trusted_and_the_bridge_says_direct() {
    let (yes, no) = ((vec![true], vec![true]), (vec![false], vec![false]));
    assert_eq!(
        opened_by_respond(&[2, 3], true),
        (Some(Trust::Trusted), yes.clone())
    );
    assert_eq!(opened_by_respond(&[2], true), (Some(Trust::Owner), yes));
    assert_eq!(
        opened_by_respond(&[2], false),
        (Some(Trust::Judged), no.clone()),
        "判官、看一眼开的"
    );
    assert_eq!(
        opened_by_respond(&[2, 4], true),
        (Some(Trust::Member), no.clone()),
        "有一句群友的"
    );
    // 只有事实、没有 `to` 的（私聊到点看一眼）：没有人叫，写了 `direct` 也一样。
    let mut logged = Logged::new();
    let Input::Command(mut received) = responds(5, &[], true) else {
        unreachable!();
    };
    if let Command::Respond { to, .. } = &mut received.command {
        to.clear();
    }
    logged.handle(Input::Command(received));
    let seen = hooked(&mut logged);
    assert_eq!(trust(&logged), Some(Trust::Unprompted));
    assert_eq!(trusted_on_the_next_call(&mut logged, seen), no);
}

/// 主人开的一轮，这一步的调用已经交给链，这时并进来一句群友的：那一次照交给链时的跑，之后的调用不再可信。
#[test]
fn an_untrusted_join_lowers_the_rest_of_the_turn_but_not_a_call_already_guarded() {
    let mut logged = three_heard();
    logged.handle(responds(5, &[2], true));
    let seen = hooked(&mut logged);
    let actions = call_tools(&mut logged.session, seen, &[("read", "{}")]);
    logged.log.extend(appended_events(&actions));
    let reply = last_reply(&logged);
    let actions = logged.handle(stored(logged.last()));
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::GuardTool { trusted: true, .. })),
        "{actions:?}"
    );
    logged.handle(responds(9, &[4], true));
    logged.handle(stored(logged.last()));
    assert_eq!(trust(&logged), Some(Trust::Member));
    let actions = logged.handle(guarded(call(reply, 1), Verdict::Allow));
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, Action::RunTool { trusted: true, .. })),
        "已经交给链的不追溯：{actions:?}"
    );
    logged.handle(done(call(reply, 1), "a"));
    let actions = logged.handle(stored(logged.last()));
    let seen = calls(&actions).remove(0).0.get();
    assert_eq!(
        trusted_on_the_next_call(&mut logged, seen),
        (vec![false], vec![false])
    );
}

/// 并进来的几条没写 `direct`（判官、看一眼），全是主人的也一样降。
#[test]
fn a_join_the_bridge_does_not_vouch_for_lowers_the_turn() {
    let mut logged = three_heard();
    logged.handle(responds(5, &[3], true));
    hooked(&mut logged);
    logged.handle(responds(9, &[2], false));
    assert_eq!(trust(&logged), Some(Trust::Judged));
}

#[test]
fn a_member_queued_into_the_turn_lowers_it() {
    let mut logged = Logged::new();
    logged.handle(says(4, owner()));
    let seen = hooked(&mut logged);
    let actions = call_tools(&mut logged.session, seen, &[("read", "{}")]);
    logged.log.extend(appended_events(&actions));
    let reply = last_reply(&logged);
    logged.allowing(stored(logged.last()));
    logged.handle(says(9, vouched()));
    assert_eq!(trust(&logged), Some(Trust::Trusted), "可信的照旧");
    logged.handle(says(10, member()));
    assert_eq!(trust(&logged), Some(Trust::Member));
    logged.handle(stored(logged.last()));
    logged.handle(done(call(reply, 1), "a"));
    let actions = logged.handle(stored(logged.last()));
    let seen = calls(&actions).remove(0).0.get();
    assert_eq!(
        trusted_on_the_next_call(&mut logged, seen),
        (vec![false], vec![false])
    );
}

/// 这一轮结束时还没听到的几句接着开一轮：照带过去的几句算，不照上一轮。
#[test]
fn the_next_turn_goes_by_what_it_carries() {
    // 群友开的一轮，最后一步里主人直接叫她：接着开的那一轮是主人叫的。
    let mut logged = three_heard();
    let seen = {
        logged.handle(responds(5, &[4], true));
        hooked(&mut logged)
    };
    logged.handle(responds(9, &[2], true));
    logged.handle(stored(logged.last()));
    logged.say(seen, "嗯");
    assert_eq!(trust(&logged), Some(Trust::Owner));
    // 主人开的一轮，最后一步里判官捎上一句：接着开的照判官的。
    let mut logged = three_heard();
    let seen = {
        logged.handle(responds(5, &[2], true));
        hooked(&mut logged)
    };
    logged.handle(responds(9, &[3], false));
    logged.handle(stored(logged.last()));
    logged.say(seen, "嗯");
    assert_eq!(trust(&logged), Some(Trust::Judged));
    // 群友开的一轮，她在写最后的回答时可信的人补了一句：排着队，接着开的那一轮是可信的人叫的。
    let mut logged = Logged::new();
    logged.handle(says(4, member()));
    let seen = hooked(&mut logged);
    speaking(&mut logged.session, seen);
    logged.handle(says(9, vouched()));
    assert_eq!(trust(&logged), Some(Trust::Member));
    let actions = answer_from(&mut logged.session, seen, 1, "嗯");
    logged.log.extend(appended_events(&actions));
    assert_eq!(trust(&logged), Some(Trust::Trusted));
}
