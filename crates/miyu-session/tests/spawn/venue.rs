//! 造的时候关掉了沙盒的场所会话派子代理（施工 VL-4，`internal/blueprint/agents.md` 第一条第 5、6 条）：工具面上有 `subagent`、
//! `send_message`，本机才有的几件照旧没有；子会话照父会话的场所、关着，沙盒开关照派出去那一刻的；开关后来开回来，不可信的
//! 那一轮派不出去、也给子代理留不了言，可信的照派；工具面造会话时定，载入以后照样。造的时候开着沙盒的没有这两件。

use miyu_kernel::event::Event;
use miyu_kernel::origin::External;

use super::*;

/// 群 `qq:group:1` 的会话，关着；`unsandboxed` 是造的时候关掉了沙盒。会话表是 `table`。
fn group(table: &Arc<Table>, unsandboxed: bool) -> Lines {
    Lines {
        venue: VenueId::parse("qq:group:1").expect("合写法"),
        group: true,
        confined: true,
        unsandboxed,
        sessions: Some(Arc::clone(table) as Arc<dyn SessionPort>),
        ..Lines::default()
    }
}

/// 拒绝那一句的原文。
const REFUSED: &str = include_str!("../../../../resources/core/permissions/no-subagents.txt");

/// 群里对应表认出的主人：这一轮可信。
fn owner() -> By {
    By::External(External {
        venue: VenueId::parse("qq:group:1").expect("合写法"),
        id: miyu_kernel::id::ExternalId::parse("qq:10002").expect("合写法"),
        owner: true,
        role: None,
        trusted: false,
    })
}

/// `by` 说一句，等到磁盘上第 `turns` 轮结束。
async fn turn_by(home: &Home, handle: &Handle, by: By, turns: usize) -> Vec<Event> {
    within(
        "回应",
        handle.command(id(&format!("v-{turns}")), by, say("去查一下")),
    )
    .await
    .expect("会话在跑");
    until_logged(home, handle.id(), |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            == turns
    })
    .await
}

#[tokio::test]
async fn an_unsandboxed_venue_session_spawns_confined_unsandboxed_children() {
    let table = Arc::new(Table::default());
    let (request, results) = first_request(group(&table, true), &table).await;
    let face = names(&request);
    for given in ["subagent", "send_message"] {
        assert!(face.contains(&given), "{face:?}");
    }
    for local in ["todowrite", "session_usage", "sessions", "ask_user"] {
        assert!(!face.contains(&local), "{local} 只给本机：{face:?}");
    }
    let [child] = table
        .made()
        .try_into()
        .unwrap_or_else(|_| panic!("群友叫的一轮也派得出去：{results:?}"));
    assert_eq!(child.venue.as_str(), "qq:group:1");
    assert!(child.confined && child.unsandboxed, "{child:?}");
    assert_eq!(child.lineage.depth, 1);

    // 子会话自己也是关掉了沙盒的场所会话：没到深度上限的照样派；到了上限的不给 `subagent`，照样能给父会话留言。
    let child_lines = |depth: u32| Lines {
        lineage: Some(Lineage {
            parent: child_id(9),
            depth,
            workspace_from: None,
        }),
        ..group(&table, true)
    };
    let (request, _) = first_request(child_lines(1), &table).await;
    assert!(names(&request).contains(&"subagent"));
    assert_eq!(table.made()[1].lineage.depth, 2, "孙代理是第 2 层");
    let (request, _) = first_request(
        child_lines(miyu_policy::JOB_DEPTH),
        &Arc::new(Table::default()),
    )
    .await;
    assert!(!names(&request).contains(&"subagent"));
    assert!(names(&request).contains(&"send_message"));
}

#[tokio::test]
async fn a_venue_session_made_with_the_sandbox_on_has_neither_tool() {
    let table = Arc::new(Table::default());
    let (request, results) = first_request(group(&table, false), &table).await;
    let face = names(&request);
    assert!(
        !face.contains(&"subagent") && !face.contains(&"send_message"),
        "{face:?}"
    );
    let [result] = results.try_into().expect("一次调用");
    assert_eq!(text(&result), "There is no tool named \"subagent\".\n");
    assert!(table.made().is_empty());
}

/// 开关开回来以后：工具面照造会话时的（载入以后也是），群友叫的一轮派子代理、给子代理留言都拒，一个都不交出去；主人叫的
/// 一轮照派，子会话的沙盒开关照派出去那一刻的（开着）。
#[tokio::test]
async fn after_the_switch_is_on_only_trusted_turns_reach_subagents() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let message = serde_json::json!({"to": "j1", "message": "接着查。"}).to_string();
    let script = Script::new([
        calls(&[subagent("甲", "Task A.")]),
        Play::Says("派出去了。"),
        calls(&[subagent("乙", "Task B."), ("send_message", message)]),
        Play::Says("派不了。"),
        calls(&[subagent("丙", "Task C.")]),
        Play::Says("派出去了。"),
    ]);
    let tools = basesystem(&home);
    let handle = home
        .create_full(&script, &tools, Opening::default(), group(&table, true))
        .await;
    turn_by(&home, &handle, stranger(), 1).await;
    assert_eq!(table.made().len(), 1);
    let switched = within(
        "回应",
        handle.command(
            id("bridge/sandbox"),
            alice(),
            Command::SetSandbox { on: true },
        ),
    )
    .await
    .expect("会话在跑");
    assert!(matches!(switched, Outcome::Accepted { .. }), "{switched:?}");
    let session = handle.id().clone();
    stop(&handle).await;
    let port = Some(Arc::clone(&table) as Arc<dyn SessionPort>);
    let cwd = environment().cwd;
    let loaded = home.load_full(&session, &script, &tools, &cwd, port).await;

    let log = turn_by(&home, &loaded, stranger(), 2).await;
    let request = &script.requests()[2].1;
    assert!(names(request).contains(&"subagent"), "工具面照造会话时的");
    let refused: Vec<&str> = results(&log)[1..].iter().map(|r| text(r)).collect();
    assert_eq!(refused, [REFUSED, REFUSED], "{log:?}");
    assert_eq!(table.made().len(), 1, "没派出去");
    assert_eq!(table.sent().len(), 1, "只有第一次的交代，没留言");

    turn_by(&home, &loaded, owner(), 3).await;
    let made = table.made();
    assert_eq!(made.len(), 2, "主人叫的一轮照派");
    assert!(made[1].confined && !made[1].unsandboxed, "{:?}", made[1]);
}
