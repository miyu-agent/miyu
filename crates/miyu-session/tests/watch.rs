//! 「空了告诉我」，执行器这两头（施工 C-6，`internal/blueprint/cross-session.md` 第六条，2026-10-01 项目主人定改了
//! 「已经空着」那一条，`session/actor.md`「被等的名单」，`session/tools.md`「订、计时、再订」）。会话表是假的：
//! 记下每一次订、每一个命令。
//!
//! - 被等的这边：订进来时已经空着的不当场发，等它下一次忙完才发；起算时刻不晚于上一次忙完的时刻的（带话又订）
//!   照样当场发；正忙时订了，忙完就发；子代理没报完不发，报完、被叫醒的那一轮也做完了才发；同一个会话只记一个；
//!   通知的编号照订的那条结果的序号，时钟停住也不重（施工 FX-3）。
//! - 等的这边：效果落了盘才订（订的是那条结果：它的序号、时刻）；那个会话不在了记 `gone`；载入再订；已经到点的载入时不订、当场
//!   作废；撤销以后不订、恢复撤销再订。

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use crate::support::table::{CHILD, OTHER, Table, WAITER, reload, session, sid, watching};
use crate::support::{Home, ask, say, stop, until_logged, within};
use miyu_kernel::event::{Body, ChildReason, ChildReported, Event, IdleReason};
use miyu_kernel::id::{CommandId, JobId, SessionId};
use miyu_kernel::ledger::PeerWatching;
use miyu_kernel::origin::{By, Session};
use miyu_kernel::session::{Command, Outcome};
use miyu_kernel::time::Timestamp;
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};

/// 订 `OTHER`，只订不发。
fn watch_other() -> Play {
    let args = serde_json::json!({"to": OTHER, "notify_when_idle": true});
    Play::calls(&[("send_message", &args.to_string())])
}

/// 说一句，等第 `turns` 轮结束。
async fn turn(home: &Home, handle: &Handle, turns: usize) -> Vec<Event> {
    ask(handle, &format!("cmd-{turns}"), say("去办"))
        .await
        .expect("会话在跑");
    ended(home, handle.id(), turns).await
}

/// 等到磁盘上第 `turns` 轮结束。
async fn ended(home: &Home, id: &SessionId, turns: usize) -> Vec<Event> {
    until_logged(home, id, |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            >= turns
    })
    .await
}

/// 等到 `done` 成立，最多十秒。
async fn until(what: &str, done: impl Fn() -> bool) {
    within(what, async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
}

/// 等一会儿，看不该来的没来。
async fn a_while() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

/// 订的那一次：那条结果的序号，起算时刻是带着那次调用的回复的时刻（施工 FX-6）。
fn watched(log: &[Event]) -> PeerWatching {
    let at = log
        .iter()
        .position(
            |event| matches!(&event.body, Body::ToolResult(result) if !result.effects.is_empty()),
        )
        .expect("订了");
    let replied = log[..at]
        .iter()
        .rev()
        .find(|event| matches!(event.body, Body::MessageAssistant(_)))
        .expect("结果前面有带调用的回复");
    PeerWatching {
        seq: log[at].seq,
        since: replied.at,
    }
}

/// 日志里的 `peer.idle`，照先后：原因、谁记的。
fn notices(log: &[Event]) -> Vec<(IdleReason, By)> {
    log.iter()
        .filter_map(|event| match &event.body {
            Body::PeerIdle(idle) => Some((idle.reason.clone(), event.by.clone())),
            _ => None,
        })
        .collect()
}

/// 这个会话发来的话的 `by`。
fn from(id: &SessionId) -> By {
    By::Session(Session { id: id.clone() })
}

#[tokio::test]
async fn the_watch_is_placed_once_its_effect_is_on_disk() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([watch_other(), Play::Says("等它。")]);
    let handle = session(&home, &script, &table).await;
    let log = turn(&home, &handle, 1).await;
    until("订", || !table.placed().is_empty()).await;
    assert_eq!(
        table.placed(),
        [(sid(OTHER), handle.id().clone(), watched(&log))],
        "订的是落了盘的那条结果：它的序号，起算时刻是带调用的那条回复的"
    );
    assert!(
        table
            .commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty(),
        "只订不发：那边一个命令都没收到"
    );
    a_while().await;
    assert_eq!(table.placed().len(), 1, "一直在等的不再订");
}

#[tokio::test]
async fn a_session_that_is_gone_is_recorded_without_waking_her() {
    let home = Home::new();
    let table = Arc::new(Table {
        gone: true,
        ..Table::default()
    });
    let script = Script::new([watch_other(), Play::Says("等它。")]);
    let handle = session(&home, &script, &table).await;
    turn(&home, &handle, 1).await;
    let log = until_logged(&home, handle.id(), |log| !notices(log).is_empty()).await;
    assert_eq!(notices(&log), [(IdleReason::Gone, By::Kernel)]);
    a_while().await;
    let turns = home
        .log(handle.id())
        .iter()
        .filter(|event| matches!(event.body, Body::TurnStarted(_)))
        .count();
    assert_eq!(turns, 1, "不在了只记下，不叫醒");
}

#[tokio::test]
async fn a_reload_places_the_watch_again_and_an_overdue_one_expires() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([watch_other(), Play::Says("等它。")]);
    let handle = session(&home, &script, &table).await;
    turn(&home, &handle, 1).await;
    until("订", || table.placed().len() == 1).await;
    let id = handle.id().clone();
    stop(&handle).await;
    drop(handle);
    let again = reload(&home, &id, &script, &table).await;
    until("载入以后再订", || table.placed().len() == 2).await;
    assert_eq!(
        table.placed()[0],
        table.placed()[1],
        "照日志再订，是同一次：序号、时刻都不变"
    );
    stop(&again).await;
    drop(again);
    // 日志整个往前挪 13 个小时：订的那一刻过了 12 小时。
    age(&home, &id, 13);
    let late = reload(&home, &id, &script, &table).await;
    let log = until_logged(&home, &id, |log| !notices(log).is_empty()).await;
    assert_eq!(
        notices(&log),
        [(IdleReason::Expired, By::Kernel)],
        "当场作废"
    );
    assert_eq!(table.placed().len(), 2, "到点的不订");
    drop(late);
}

#[tokio::test]
async fn undoing_the_watch_and_restoring_it() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([watch_other(), Play::Says("等它。")]);
    let handle = session(&home, &script, &table).await;
    turn(&home, &handle, 1).await;
    until("订", || table.placed().len() == 1).await;
    ask(&handle, "undo", Command::Revert { turn: None })
        .await
        .expect("在跑");
    a_while().await;
    assert_eq!(table.placed().len(), 1, "撤掉了不订");
    ask(&handle, "redo", Command::Unrevert).await.expect("在跑");
    until("恢复撤销以后再订", || table.placed().len() == 2).await;
    assert_eq!(table.placed()[0], table.placed()[1]);
}

// 原来这里断言「订进来已经空着就当场发」：2026-10-01 项目主人定改成下面两条——空着先不发（真模型撞见带出
// 的是旧回答），起算时刻不晚于忙完的时刻的（带话又订）照样当场发。

#[tokio::test]
async fn an_idle_session_waits_for_its_next_turn_to_send() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([
        Play::Says("  CI 修好了。\n细节在下面。"),
        Play::Says("又跑了一轮。"),
    ]);
    let handle = session(&home, &script, &table).await;
    turn(&home, &handle, 1).await;
    until("它真空下来再取起算时刻", || !handle.busy()).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    let since = crate::support::now();
    handle.watch(sid(WAITER), watching(7, since)).expect("在跑");
    a_while().await;
    assert!(table.notices().is_empty(), "订进来的时候已经空着：不当场发");
    turn(&home, &handle, 2).await;
    until("通知", || table.notices().len() == 1).await;
    let this = handle.id().clone();
    let [(to, id, by, status)] = table.notices().try_into().unwrap();
    // 编号是那次订的那条结果的序号，不是新忙完的时刻；带的是新那一轮的第一行，不是旧的。
    let expected_id = format!("{this}/idle/{WAITER}/7");
    assert_eq!(to, sid(WAITER));
    assert_eq!(id.as_str(), expected_id);
    assert_eq!(by, from(&this));
    assert_eq!(status.as_deref(), Some("又跑了一轮。"));
    a_while().await;
    assert_eq!(table.notices().len(), 1, "发了就清掉");
}

#[tokio::test]
async fn watching_since_before_an_already_finished_turn_sends_at_once() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([Play::Says("CI 修好了。")]);
    let handle = session(&home, &script, &table).await;
    // 起算时刻在这一轮开始之前取，模拟「带话又订」这边手慢：那边先忙完才 `add_waiter`，照样当场发。
    let since = crate::support::now();
    turn(&home, &handle, 1).await;
    handle.watch(sid(WAITER), watching(3, since)).expect("在跑");
    until("通知", || table.notices().len() == 1).await;
    let [(to, _, _, status)] = table.notices().try_into().unwrap();
    assert_eq!(to, sid(WAITER));
    assert_eq!(status.as_deref(), Some("CI 修好了。"));
}

// 正忙时订了，忙完就发：这一条没跟着 2026-10-01 的改动变。

#[tokio::test]
async fn a_busy_session_sends_it_when_its_turn_ends_and_keeps_one_per_watcher() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([Play::Holds]);
    let handle = session(&home, &script, &table).await;
    ask(&handle, "go", say("跑测试")).await.expect("在跑");
    let first = Timestamp::parse("2026-10-01T09:00:00.000Z").unwrap();
    let second = Timestamp::parse("2026-10-01T09:05:00.000Z").unwrap();
    handle.watch(sid(WAITER), watching(5, first)).expect("在跑");
    handle
        .watch(sid(WAITER), watching(9, second))
        .expect("在跑");
    handle.watch(sid(OTHER), watching(5, first)).expect("在跑");
    a_while().await;
    assert!(table.notices().is_empty(), "忙着不发");
    ask(
        &handle,
        "stop",
        Command::Interrupt {
            queued: miyu_kernel::session::Queued::Return,
        },
    )
    .await
    .expect("在跑");
    until("通知", || table.notices().len() == 2).await;
    a_while().await;
    let sent: Vec<(SessionId, String)> = table
        .notices()
        .into_iter()
        .map(|(to, id, ..)| (to, id.as_str().to_string()))
        .collect();
    let this = handle.id();
    assert_eq!(sent.len(), 2, "同一个会话只记一个：{sent:?}");
    assert!(sent.contains(&(sid(WAITER), format!("{this}/idle/{WAITER}/9"))));
    assert!(sent.contains(&(sid(OTHER), format!("{this}/idle/{OTHER}/5"))));
}

#[tokio::test]
async fn a_session_waiting_for_its_subagent_is_not_idle() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let args = serde_json::json!({"description": "查 CI", "prompt": "看看 CI 为什么红"});
    let script = Script::new([
        Play::calls(&[("subagent", &args.to_string())]),
        Play::Says("派出去了。"),
        Play::Says("子代理说修好了。"),
    ]);
    let handle = session(&home, &script, &table).await;
    turn(&home, &handle, 1).await;
    handle
        .watch(
            sid(WAITER),
            watching(5, Timestamp::parse("2026-10-01T09:00:00.000Z").unwrap()),
        )
        .expect("在跑");
    a_while().await;
    assert!(table.notices().is_empty(), "子代理还没报，不算空");
    let reported = ChildReported {
        job: JobId::new(1).unwrap(),
        session: sid(CHILD),
        reason: ChildReason::Done,
        text: "CI 修好了。".to_string(),
        truncated: false,
        person: false,
        by_model: false,
        running: None,
    };
    let outcome = within(
        "回报",
        handle.command(
            CommandId::parse(&format!("{CHILD}/report/3")).unwrap(),
            from(&sid(CHILD)),
            Command::Report(reported),
        ),
    )
    .await
    .expect("在跑");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    until("通知", || table.notices().len() == 1).await;
    let log = ended(&home, handle.id(), 2).await;
    assert!(
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            == 2,
        "回报叫醒的那一轮也做完了才发"
    );
    let [(_, _, _, status)] = table.notices().try_into().unwrap();
    assert_eq!(status.as_deref(), Some("子代理说修好了。"));
}

/// 施工 FX-3：等的那一边时钟停住时两次订落在同一毫秒，编号照订的那条结果的序号，又订了一次的是新的编号，内核不会当成
/// 重的吞掉；同一次订再交一遍（载入、恢复撤销以后再订）还是同一个编号，内核认得出是重的。起算时刻在未来：只有这个会话
/// 忙起来才上膛。
#[tokio::test]
async fn the_notice_id_follows_the_watch_not_the_moment() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([
        Play::Says("第一轮。"),
        Play::Says("第二轮。"),
        Play::Says("第三轮。"),
    ]);
    let handle = session(&home, &script, &table).await;
    let stuck = Timestamp::parse("2100-01-01T00:00:00.000Z").unwrap();
    for (n, seq) in [(1, 5), (2, 5), (3, 9)] {
        handle
            .watch(sid(WAITER), watching(seq, stuck))
            .expect("在跑");
        turn(&home, &handle, n).await;
        until("通知", || table.notices().len() == n).await;
    }
    let this = handle.id();
    let ids: Vec<String> = table
        .notices()
        .into_iter()
        .map(|(_, id, ..)| id.as_str().to_string())
        .collect();
    assert_eq!(
        ids,
        [
            format!("{this}/idle/{WAITER}/5"),
            format!("{this}/idle/{WAITER}/5"),
            format!("{this}/idle/{WAITER}/9"),
        ],
        "同一次订是同一个编号，又订了一次是新的"
    );
}

/// 八十年多一点，照小时：日志往后挪这么多，会话的时钟就停在 2100 年以后（`clock.rs`：会话里的时刻不往回走）。
const FAR: i64 = 80 * 366 * 24;

/// 施工 FX-5，等的这一边：会话的时钟停在前头时（日志里的时刻在未来，系统时间往回拨了），订的起算时刻是未来的那一刻。
/// 交给被等的那一边的起算时刻得照系统时间：两个会话的钟不能互相比。原来原样交过去，被等的那一边拿它和自己记的忙完时刻比，
/// 订在它忙完以前的被当成订在以后，通知不来。
#[tokio::test]
async fn a_watcher_whose_clock_stands_ahead_places_the_watch_at_the_system_time() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([
        Play::Says("先说一句。"),
        watch_other(),
        Play::Says("等它。"),
    ]);
    let handle = session(&home, &script, &table).await;
    turn(&home, &handle, 1).await;
    let id = handle.id().clone();
    stop(&handle).await;
    drop(handle);
    age(&home, &id, -FAR);
    let before = crate::support::now();
    let stuck = reload(&home, &id, &script, &table).await;
    let log = turn(&home, &stuck, 2).await;
    until("订", || !table.placed().is_empty()).await;
    let after = crate::support::now();
    let ledger = watched(&log);
    assert!(ledger.since > after, "账本里的起算时刻照会话的钟，在未来");
    let (_, _, placed) = table.placed().remove(0);
    assert_eq!(placed.seq, ledger.seq, "还是那一次订");
    assert!(
        before <= placed.since && placed.since <= after,
        "交过去的起算时刻是订的那一刻的系统时间：{:?}",
        placed.since
    );
}

/// 施工 FX-5，被等的这一边：它的时钟停在前头时，忙完的时刻不能照会话的钟记。原来照会话的钟记成未来的那一刻，谁来订一个
/// 早就空着的它，都被当成「订在它忙完以前」，当场收到它上一轮的旧话。
#[tokio::test]
async fn a_watched_session_whose_clock_stands_ahead_does_not_send_its_old_answer() {
    let home = Home::new();
    let table = Arc::new(Table::default());
    let script = Script::new([
        Play::Says("开头。"),
        Play::Says("上一轮的话。"),
        Play::Says("这一轮的话。"),
    ]);
    let handle = session(&home, &script, &table).await;
    turn(&home, &handle, 1).await;
    let id = handle.id().clone();
    stop(&handle).await;
    drop(handle);
    age(&home, &id, -FAR);
    let stuck = reload(&home, &id, &script, &table).await;
    turn(&home, &stuck, 2).await;
    until("它真空下来再取起算时刻", || !stuck.busy()).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    let since = crate::support::now();
    stuck.watch(sid(WAITER), watching(7, since)).expect("在跑");
    a_while().await;
    assert!(
        table.notices().is_empty(),
        "订进来的时候它早就空着：不当场发上一轮的话"
    );
    turn(&home, &stuck, 3).await;
    until("通知", || table.notices().len() == 1).await;
    let [(_, _, _, status)] = table.notices().try_into().unwrap();
    assert_eq!(status.as_deref(), Some("这一轮的话。"));
}

/// 把会话 `id` 的日志里每一条的时刻往前挪 `hours` 小时。
fn age(home: &Home, id: &SessionId, hours: i64) {
    let dir = home.root.session_dir(id);
    for entry in std::fs::read_dir(&dir).expect("读得了会话目录") {
        let path = entry.expect("读得了").path();
        if path
            .extension()
            .is_none_or(|extension| extension != "jsonl")
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("读得了");
        let aged: Vec<String> = text
            .lines()
            .map(|line| {
                let mut event: serde_json::Value = serde_json::from_str(line).expect("一行一条");
                let at = Timestamp::parse(event["at"].as_str().expect("有时刻")).expect("合写法");
                let earlier = Timestamp::from_unix_millis(at.unix_millis() - hours * 3_600_000)
                    .expect("在范围里");
                event["at"] = serde_json::to_value(earlier).expect("写得成 JSON");
                serde_json::to_string(&event).expect("写得成 JSON")
            })
            .collect();
        std::fs::write(&path, aged.join("\n") + "\n").expect("写得了");
    }
}
