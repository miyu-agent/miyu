//! 撤掉长期目标以前的会话照常用（施工 GOAL-RM，`internal/blueprint/kernel/events.md`「种类」第 12 条）：日志里带着 `goal.*`
//! 五种事件、模块 `goal` 交进来的续轮消息（`cause` 是 `goal-<第几轮>-<UUIDv7>`，第一轮带人敲的 `/goal` 那一行）和它开的那一轮，
//! 新核心照常载入、画视图、接着说、撤销、恢复、压缩、导出再导入。`goal.*` 读成不认识的种类：账本不查、上下文不进、视图不画；
//! 续轮消息照别的模块发的话画，不再有 `round`。

use std::io::Write as _;

use serde_json::{Value, json};

use miyu_kernel::event::{Body, Event};
use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};

use crate::support::*;

/// 旧核心续轮消息的开头（`resources/core/goal/round.txt` 撤掉以前的那一份，照它的头两行）。
const ROUND: &str = "<goal_round>\nYour standing objective, set by the user with /goal. These rounds start on their own while the session is idle.\nObjective: 把测试修绿  ·  Round 1 of 3\n</goal_round>";

/// 会话的第一段日志。
fn segment(home: &Home, session: &str) -> std::path::PathBuf {
    home.root
        .session_dir(&SessionId::parse(session).expect("合写法"))
        .join("000000000001.jsonl")
}

/// 照旧核心的写法，在第一段末尾接上一段长期目标：人 `/goal` 设下，续轮消息开一轮、她答一句，载入时记成停着，人接着跑，
/// 到了轮数上限记卡住。序号接着日志最后一条，时刻同它。交回续轮消息的序号。
fn append_old_goal(home: &Home, session: &str) -> u64 {
    let log = home.log(session);
    let last = log.last().expect("有日志");
    let next = last.seq.get() + 1;
    let at = serde_json::to_value(last).expect("写得成")["at"].clone();
    let model = log
        .iter()
        .rfind(|event| matches!(event.body, Body::MessageAssistant(_)))
        .map(|event| serde_json::to_value(&event.by).expect("写得成"))
        .expect("第一轮她答过");
    let (message, turn) = (next + 1, next + 2);
    let cause = "goal-1-01938f2a-7b3c-7d4e-8f90-a1b2c3d4e5f6";
    let person = json!({"kind": "person"});
    let kernel = json!({"kind": "kernel"});
    let goal = json!({"kind": "module", "id": "goal"});
    let lines = [
        json!({"seq": next, "at": at, "kind": "goal.set", "by": person, "cause": "old-g1", "body": {"text": "把测试修绿", "limit": 3}}),
        json!({"seq": message, "at": at, "kind": "message.user", "by": goal, "cause": cause, "body": {"blocks": [{"type": "text", "text": ROUND}], "command": {"name": "goal", "text": "/goal --rounds 3 把测试修绿"}}}),
        json!({"seq": turn, "at": at, "kind": "turn.started", "turn": turn, "by": kernel, "cause": cause, "body": {"trigger": message}}),
        json!({"seq": next + 3, "at": at, "kind": "message.assistant", "turn": turn, "by": model, "cause": cause, "body": {"blocks": [{"type": "text", "text": "修好了一半。"}], "seen": turn}}),
        json!({"seq": next + 4, "at": at, "kind": "turn.ended", "turn": turn, "by": kernel, "cause": cause, "body": {"reason": "completed"}}),
        json!({"seq": next + 5, "at": at, "kind": "goal.paused", "by": kernel, "body": {}}),
        json!({"seq": next + 6, "at": at, "kind": "goal.changed", "by": person, "cause": "old-g2", "body": {"text": "把测试修绿再写文档"}}),
        json!({"seq": next + 7, "at": at, "kind": "goal.resumed", "by": person, "cause": "old-g3", "body": {}}),
        json!({"seq": next + 8, "at": at, "kind": "goal.ended", "by": kernel, "body": {"outcome": "blocked", "reason": "到了轮数上限"}}),
    ];
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(segment(home, session))
        .expect("打得开");
    for line in lines {
        writeln!(file, "{line}").expect("写得进");
    }
    message
}

/// 视图里的条目。
async fn entries(client: &mut Client, id: &str, session: &str) -> Vec<Value> {
    let reply = client
        .call(id, "view.page", json!({"session": session, "view": true}))
        .await;
    reply["result"]["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .clone()
}

fn ok(reply: &Value) -> &Value {
    assert!(reply.get("error").is_none(), "{reply}");
    &reply["result"]
}

/// 种类是 `kind` 的事件有几条。
fn count(log: &[Event], kind: &str) -> usize {
    log.iter().filter(|event| event.body.kind() == kind).count()
}

#[tokio::test]
async fn a_session_with_an_old_goal_loads_and_carries_on() {
    let home = Home::new();
    // 旧核心：说一句很长的话（压缩时压得掉它，出厂的尾巴是 16000 token），她答一句。
    let old = home.core(&Script::new([Play::Says("一。")]).window(1_000_000));
    let mut client = Client::connect(std::sync::Arc::clone(&old));
    client.hello().await;
    let session = client.create("c1", "~").await;
    client.say("s1", &session, &"x".repeat(70_000)).await;
    home.until_turns(&session, 1).await;
    old.stop_sessions().await;
    drop(client);
    let round = append_old_goal(&home, &session);
    let before = std::fs::read(segment(&home, &session)).expect("读得出");

    // 新核心：载入不出错，旧的几条原样留着。
    let script = Script::new([
        Play::Says("二。"),
        Play::Says(
            "<analysis>a</analysis>\n<summary>\nThe user asked to fix the tests.\n</summary>",
        ),
    ])
    .window(1_000_000);
    let core = home.core(&script);
    let mut client = Client::connect(std::sync::Arc::clone(&core));
    client.hello().await;
    let subscribed = client.subscribe("w1", &session).await;
    assert!(
        ok(&subscribed).get("goal").is_none(),
        "订阅回应不再带 goal：{subscribed}"
    );
    let shown = entries(&mut client, "v1", &session).await;
    let users: Vec<&Value> = shown
        .iter()
        .filter(|entry| entry["kind"] == "user")
        .collect();
    assert_eq!(users.len(), 2, "人的一句、续轮消息：{shown:?}");
    let continued = users[1];
    assert_eq!(
        continued["from"],
        json!({"kind": "module", "id": "goal"}),
        "续轮消息照别的模块发的话画：{continued}"
    );
    assert_eq!(continued["text"], "/goal --rounds 3 把测试修绿");
    assert_eq!(continued["command"], "goal");
    assert!(continued.get("round").is_none(), "没有 round：{continued}");
    assert!(
        shown
            .iter()
            .all(|entry| !entry.to_string().contains("goal.")),
        "goal.* 不画：{shown:?}"
    );
    let view = client
        .call(
            "w2",
            "subscribe",
            json!({"session": session, "stream": "view"}),
        )
        .await;
    let status = &ok(&view)["status"];
    assert!(
        status.is_object() && status.get("goal").is_none(),
        "会话状态没有 goal：{view}"
    );

    // 接着说一句：续轮消息和她那句照旧在上下文里，goal.* 不进。
    client.say("s2", &session, "接着说").await;
    home.until_turns(&session, 3).await;
    let request = serde_json::to_string(&script.requests()[0].1.messages).expect("JSON");
    assert!(request.contains("Your standing objective"), "{request}");
    assert!(request.contains("修好了一半。"), "{request}");
    assert!(
        !request.contains("到了轮数上限"),
        "goal.ended 不进：{request}"
    );
    assert!(
        !script.requests()[0]
            .1
            .tools
            .iter()
            .any(|tool| tool.name == "goal"),
        "工具面上没有 goal"
    );

    // 撤销、恢复、压缩：照常。
    let undone = client
        .call("u1", "session.revert", json!({"session": session}))
        .await;
    assert_eq!(ok(&undone)["said"], json!("接着说"), "{undone}");
    let restored = client
        .call("u2", "session.unrevert", json!({"session": session}))
        .await;
    ok(&restored);
    let compacted = client
        .call("k1", "session.compact", json!({"session": session}))
        .await;
    ok(&compacted);
    home.until_turns(&session, 4).await;
    let log = home.log(&session);
    assert_eq!(count(&log, "context.compacted"), 1, "压了");
    for kind in [
        "goal.set",
        "goal.changed",
        "goal.paused",
        "goal.resumed",
        "goal.ended",
    ] {
        assert_eq!(count(&log, kind), 1, "{kind} 原样留着");
    }
    let after = std::fs::read(segment(&home, &session)).expect("读得出");
    assert!(after.starts_with(&before), "旧的几行一个字节不动");
    assert!(
        log.iter()
            .any(|event| event.seq.get() == round && matches!(&event.body, Body::MessageUser(_))),
        "续轮消息还在"
    );
    let shown = entries(&mut client, "v2", &session).await;
    assert!(
        shown
            .iter()
            .any(|entry| entry["kind"] == "user" && entry["text"] == "接着说"),
        "恢复以后那句话画回来了：{shown:?}"
    );

    // 导出、导入另一个数据根：日志一个字节不差，那边照常读。
    let bundle = home.work.join("old-goal.zip");
    let exported = client
        .call(
            "e1",
            "session.export",
            json!({"session": session, "format": "bundle", "to": {"path": bundle}}),
        )
        .await;
    ok(&exported);
    let other = Home::new();
    let mut there = Client::connect(other.core(&Script::new([])));
    there.hello().await;
    let imported = there
        .call("i1", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(ok(&imported)["sessions"], json!([session]), "{imported}");
    assert_eq!(
        std::fs::read(segment(&other, &session)).expect("读得出"),
        std::fs::read(segment(&home, &session)).expect("读得出"),
        "一个字节不差"
    );
    let shown = entries(&mut there, "v3", &session).await;
    assert!(
        shown.iter().any(|entry| entry["kind"] == "user"),
        "导进来的照常画：{shown:?}"
    );
}
