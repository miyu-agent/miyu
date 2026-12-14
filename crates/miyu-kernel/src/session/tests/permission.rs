//! 切权限级别（`internal/designs/02-内核.md` 第六节「权限级别怎么切」）：空闲时切；切到一样的；不认识的
//! 级别；请求在路上时收紧、放宽；工具在跑时收紧；拦下以后这一步齐了；一步里来回切；回合开头切；
//! 挂接点跑完以后切；收紧成工作区；只读开着时改常用的那一级；环境变了以后切。

use super::executor::*;
use super::*;
use crate::event::{Decision, Level, PolicyChanged, ToolStatus};

/// 编号是 `n` 的命令：主人切权限级别，改哪样写哪样。
pub(super) fn switch(n: u64, level: Option<Level>, read_only: Option<bool>) -> Input {
    Input::Command(Received {
        id: id(n),
        by: person(),
        at: at(n % 60),
        command: Command::SetPermission { level, read_only },
    })
}

/// 编号是 `n` 的命令：主人开关只读。
pub(super) fn read_only(n: u64, on: bool) -> Input {
    switch(n, None, Some(on))
}

/// 替身的模板写出来的权限那一块。
fn level_fact(level: &str) -> String {
    format!(r#"<p l="{level}"/>"#)
}

/// 一条只换了权限的 `session.policy_changed`：换成的权限。
fn switched_to(event: &Event) -> &Permission {
    let changed = match &event.body {
        Body::PolicyChanged(changed) => Some(&**changed),
        _ => None,
    };
    match changed {
        Some(PolicyChanged {
            policy: None,
            permission: Some(permission),
            model: None,
            replaced: None,
            persona: None,
            preset: None,
            effort: None,
            context: None,
            vision: None,
            compaction_line: None,
            from: _,
            voice_max_ms: None,
            sandbox: None,
            shift: None,
            auto_compaction_disabled: None,
        }) => permission,
        _ => panic!(
            "应该是只换了权限的 session.policy_changed：{:?}",
            event.body
        ),
    }
}

fn permission(level: Level, read_only: bool) -> Permission {
    Permission { level, read_only }
}

/// 第 `seen` 号请求交给了执行器。
fn asks(actions: &[Action], seen: u64) -> bool {
    calls(actions).first().map(|(seen, _)| *seen) == Some(seq(seen))
}

#[test]
fn switching_while_idle_is_recorded_and_injected_when_the_next_turn_opens() {
    let mut session = asking();
    answer(&mut session, 5, "好");
    allowing(&mut session, stored(8));
    let actions = allowing(&mut session, read_only(2, true));
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[9]));
    assert_eq!(
        switched_to(&events[0]),
        &permission(Level::Full, true),
        "两格都写"
    );
    assert_eq!(
        (
            events[0].by.clone(),
            events[0].cause.clone(),
            events[0].turn
        ),
        (person(), Some(id(2)), None)
    );
    assert_eq!(
        replies(&allowing(&mut session, stored(9))),
        [&accepted_reply(2, &[9])]
    );
    // 下一个回合开始时注入只读的那一块；环境没变，那一块不注入。
    let actions = allowing(&mut session, send(3, "再看看"));
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[10, 11, 12]));
    assert_eq!(fact_of(&events[2]).text, level_fact("read_only"));
}

/// 换级别的那一条带上换以前人设的级别（施工 PL-1）：头打开老会话，一页里第一次换级别以前的几句也画得对。头一次换的
/// 照造会话时的，之后的照上一次换成的；两格都写。
#[test]
fn a_switch_records_the_permission_it_switched_from() {
    let mut session = session();
    let mut froms = Vec::new();
    for (n, input) in [read_only(1, true), read_only(2, false)]
        .into_iter()
        .enumerate()
    {
        let actions = allowing(&mut session, input);
        let line: serde_json::Value =
            serde_json::from_str(&appended_events(&actions)[0].to_line()).unwrap();
        froms.push(line["body"]["from"].clone());
        allowing(&mut session, stored(n as u64 + 2));
    }
    assert_eq!(
        froms,
        [
            serde_json::json!({"level": "full", "read_only": false}),
            serde_json::json!({"level": "full", "read_only": true}),
        ]
    );
}

#[test]
fn switching_to_the_same_level_is_accepted_and_records_nothing() {
    let mut session = session();
    assert_eq!(
        allowing(&mut session, read_only(1, false)),
        [accepted_reply(1, &[])]
    );
    assert_eq!(
        allowing(&mut session, switch(2, Some(Level::Full), None)),
        [accepted_reply(2, &[])]
    );
    assert_eq!(
        allowing(&mut session, switch(3, None, None)),
        [accepted_reply(3, &[])]
    );
    assert_eq!(
        allowing(&mut session, read_only(1, false)),
        [accepted_reply(1, &[])],
        "同一个编号再来，照上一次回应"
    );
    assert_eq!(
        appended(&allowing(&mut session, send(4, "hi"))).first(),
        Some(&seq(2))
    );
}

#[test]
fn an_unknown_level_is_rejected() {
    let mut session = session();
    let root = Some(Level::Other("root".to_string()));
    assert_eq!(
        allowing(&mut session, switch(1, root, Some(true))),
        [Action::Reply {
            id: id(1),
            outcome: Outcome::Rejected {
                reason: Reason::UnknownLevel,
                about: Vec::new(),
            },
        }]
    );
    assert_eq!(Reason::UnknownLevel.code(), "unknown_level");
    // 只读那一格也没改：开回合时还是完全放开。
    let actions = allowing(&mut session, send(2, "hi"));
    assert_eq!(appended(&actions), seqs(&[2, 3, 4, 5]));
    assert_eq!(
        fact_of(&appended_events(&actions)[3]).text,
        level_fact("full")
    );
}

#[test]
fn tightening_while_asking_denies_the_writes_in_the_reply() {
    let mut session = asking();
    let actions = allowing(&mut session, read_only(2, true));
    assert_eq!(appended(&actions), seqs(&[6]));
    assert_eq!(
        appended_events(&actions)[0].turn,
        Some(turn3()),
        "回合进行中切的带上这个回合"
    );
    let actions = call_tools(
        &mut session,
        5,
        &[("read", "{}"), ("write", "{}"), ("shell", "{}")],
    );
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[7, 8, 9]));
    assert_eq!(
        result_of(&events[2]),
        (
            call(7, 2),
            ToolStatus::Denied,
            By::Kernel,
            "read only".to_string()
        )
    );
    assert_eq!(events[2].cause, Some(id(1)));
    // 读的、跑命令的照常派：命令在只读的沙盒里跑。
    assert_eq!(ran(&allowing(&mut session, stored(9))), [call(7, 1)]);
    assert_eq!(
        ran(&allowing(&mut session, done(call(7, 1), "a"))),
        [call(7, 3)]
    );
}

#[test]
fn tightening_while_tools_run_denies_the_waiting_writes() {
    let mut session = asking();
    call_tools(&mut session, 5, &[("read", "{}"), ("write", "{}")]);
    assert_eq!(ran(&allowing(&mut session, stored(7))), [call(6, 1)]);
    let actions = allowing(&mut session, read_only(2, true));
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[8, 9]));
    assert_eq!(
        result_of(&events[1]),
        (
            call(6, 2),
            ToolStatus::Denied,
            By::Kernel,
            "read only".to_string()
        )
    );
    assert!(ran(&actions).is_empty() && calls(&actions).is_empty());
    // 读的跑完了，这一步齐了：只读的那一块排在结果后面，然后请求。
    let actions = allowing(&mut session, done(call(6, 1), "a"));
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[10, 11]));
    assert_eq!(fact_of(&events[1]).text, level_fact("read_only"));
    assert_eq!(
        (
            events[1].by.clone(),
            events[1].cause.clone(),
            events[1].turn
        ),
        (By::Kernel, Some(id(1)), Some(turn3()))
    );
    assert!(asks(&allowing(&mut session, stored(11)), 11));
}

#[test]
fn a_step_left_with_nothing_to_run_asks_again() {
    let mut session = asking();
    call_tools(&mut session, 5, &[("write", "{}")]);
    // 回复还没落盘，调用还没派：拦下了就齐了，当场查事实。
    let actions = allowing(&mut session, read_only(2, true));
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[8, 9, 10]));
    assert_eq!(result_of(&events[1]).1, ToolStatus::Denied);
    assert_eq!(fact_of(&events[2]).text, level_fact("read_only"));
    let actions = allowing(&mut session, stored(10));
    assert!(ran(&actions).is_empty(), "拦下的不派");
    assert!(asks(&actions, 10));
}

#[test]
fn loosening_while_asking_takes_effect_at_the_next_request() {
    let mut session = session();
    allowing(&mut session, read_only(1, true));
    assert_eq!(
        appended(&allowing(&mut session, send(2, "hi"))),
        seqs(&[3, 4, 5, 6])
    );
    allowing(&mut session, stored(6));
    allowing(&mut session, hooks_done(TurnId::new(seq(4)), Vec::new()));
    assert_eq!(
        appended(&allowing(&mut session, read_only(3, false))),
        seqs(&[7])
    );
    // 这次回复里写文件的还是拦下；这一步齐了，换回完全放开，注入一块。
    let actions = call_tools(&mut session, 6, &[("write", "{}")]);
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[8, 9, 10, 11]));
    assert_eq!(result_of(&events[2]).1, ToolStatus::Denied);
    assert_eq!(fact_of(&events[3]).text, level_fact("full"));
    assert!(asks(&allowing(&mut session, stored(11)), 11));
    // 之后写文件照常派。
    call_tools(&mut session, 11, &[("write", "{}")]);
    assert_eq!(ran(&allowing(&mut session, stored(13))), [call(12, 1)]);
}

#[test]
fn switching_back_and_forth_within_a_step_injects_nothing() {
    let mut session = asking();
    call_tools(&mut session, 5, &[("read", "{}")]);
    allowing(&mut session, stored(7));
    assert_eq!(
        appended(&allowing(&mut session, read_only(2, true))),
        seqs(&[8])
    );
    assert_eq!(
        appended(&allowing(&mut session, read_only(3, false))),
        seqs(&[9])
    );
    let actions = allowing(&mut session, done(call(6, 1), "a"));
    assert_eq!(appended(&actions), seqs(&[10]), "和最近那一块一样，不注入");
    assert!(asks(&allowing(&mut session, stored(10)), 10));
}

#[test]
fn a_switch_at_the_start_of_a_turn_is_injected_after_the_hooks() {
    let mut session = session();
    allowing(&mut session, send(1, "hi"));
    assert_eq!(
        appended(&allowing(&mut session, read_only(2, true))),
        seqs(&[6])
    );
    allowing(&mut session, stored(6));
    let actions = allowing(
        &mut session,
        hooks_done(turn3(), vec![injection("memory", "<memory/>")]),
    );
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[7, 8]));
    assert_eq!(fact_of(&events[1]).text, level_fact("read_only"));
    assert_eq!(events[1].by, By::Kernel);
    assert!(asks(&allowing(&mut session, stored(8)), 8));
}

#[test]
fn a_switch_after_the_hooks_is_checked_on_the_spot() {
    // 挂接点跑完了、还没落盘时切的：当场查，排在切的后面。
    let mut session = session();
    allowing(&mut session, send(1, "hi"));
    allowing(&mut session, stored(5));
    allowing(
        &mut session,
        hooks_done(turn3(), vec![injection("memory", "<memory/>")]),
    );
    let actions = allowing(&mut session, read_only(2, true));
    assert_eq!(appended(&actions), seqs(&[7, 8]));
    assert_eq!(
        fact_of(&appended_events(&actions)[1]).text,
        level_fact("read_only")
    );
    assert!(asks(&allowing(&mut session, stored(8)), 8));
}

#[test]
fn the_facts_after_a_switch_keep_the_directory_of_the_turn() {
    let mut session = asking();
    allowing(&mut session, Input::Environment(environment("~/elsewhere")));
    allowing(&mut session, read_only(2, true));
    call_tools(&mut session, 5, &[("read", "{}")]);
    allowing(&mut session, stored(8));
    let actions = allowing(&mut session, done(call(7, 1), "a"));
    let events = appended_events(&actions);
    assert_eq!(appended(&actions), seqs(&[9, 10]), "环境那一块不注入");
    assert_eq!(fact_of(&events[1]).kind.as_str(), "permission");
}

/// 派出去执行的那一次调用带的级别。
fn run_permission(actions: &[Action]) -> Option<Permission> {
    actions.iter().find_map(|action| match action {
        Action::RunTool { permission, .. } => Some(permission.clone()),
        _ => None,
    })
}

/// 派出去执行时带着那一刻实际生效的那一级（施工 5-4 上）：执行器照它给命令写沙盒的规格。
#[test]
fn a_call_is_sent_to_run_with_the_level_in_effect() {
    let mut usual = asking();
    call_tools(&mut usual, 5, &[("read", "{}")]);
    usual.handle(stored(7));
    let actions = usual.handle(guarded(call(6, 1), Verdict::Allow));
    assert_eq!(
        run_permission(&actions),
        Some(permission(Level::Full, false))
    );
    let mut session = session();
    session.handle(read_only(1, true));
    session.handle(send(2, "hi"));
    session.handle(stored(6));
    session.handle(hooks_done(TurnId::new(seq(4)), Vec::new()));
    // 请求在路上时关了只读：放宽的等下一次请求，这一步派出去的还是只读。
    session.handle(read_only(3, false));
    call_tools(&mut session, 6, &[("read", "{}")]);
    let guarding = guards(&session.handle(stored(9)));
    assert_eq!(guarding.len(), 1, "{guarding:?}");
    let actions = session.handle(guarded(guarding[0], Verdict::Allow));
    assert_eq!(
        run_permission(&actions),
        Some(permission(Level::Full, true))
    );
}

/// 等人确认时放宽了：回答以后派出去的，带的还是这一步实际生效的那一级，放宽的等下一步（施工 5-4 上）。
#[test]
fn an_approved_call_runs_with_the_level_in_effect() {
    use super::approval::{answer, ask};
    let mut session = asking();
    call_tools(&mut session, 5, &[("read", "{}")]);
    session.handle(stored(7));
    session.handle(read_only(2, true));
    session.handle(guarded(call(6, 1), ask(Access::Read, false)));
    session.handle(read_only(3, false));
    session.handle(answer(4, call(6, 1), Decision::Once, None));
    let actions = session.handle(stored(11));
    assert_eq!(
        run_permission(&actions),
        Some(permission(Level::Full, true))
    );
}

/// 只读时链说要问人、要的是写入（施工 4-15 补的定点用例：随机测试里这条路一千例才一两回，挪进了长跑）：不问人，内核
/// 当场拦下。跑命令的照规则不算写入，收紧时不拦，等链的结论。
#[test]
fn under_read_only_an_ask_to_write_is_denied_on_the_spot() {
    use super::approval::ask;
    use crate::tool::Access;
    let mut session = asking();
    call_tools(&mut session, 5, &[("shell", "{}")]);
    assert_eq!(guards(&session.handle(stored(7))), [call(6, 1)]);
    let actions = session.handle(read_only(2, true));
    assert!(
        appended_events(&actions)
            .iter()
            .all(|event| !matches!(event.body, Body::ToolResult(_))),
        "收紧时不拦跑命令的"
    );
    let actions = session.handle(guarded(call(6, 1), ask(Access::Write, false)));
    let events = appended_events(&actions);
    assert_eq!(
        result_of(&events[0]),
        (
            call(6, 1),
            ToolStatus::Denied,
            By::Kernel,
            "read only".to_string()
        )
    );
    assert!(
        events
            .iter()
            .all(|event| !matches!(event.body, Body::ApprovalRequested(_))),
        "不问人"
    );
}
