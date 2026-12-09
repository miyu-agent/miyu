//! 会话状态（施工 9-8 补上，`internal/blueprint/view.md`「会话状态」）：订阅视图流的回应带整份 `status`；跑一轮时推 `view.status`，
//! 先 `running`、最后 `idle`，用量跟着变；切权限、改待办这些落了盘的变化也推；没变的不推。

use serde_json::{Value, json};

use miyu_session::testkit::{Play, Script};

use crate::support::*;

/// 订阅视图流，交回回应。
async fn subscribe_view(client: &mut Client, session: &str) -> Value {
    client
        .call(
            "v1",
            "subscribe",
            json!({"session": session, "stream": "view"}),
        )
        .await
}

/// 发一条请求，读到它的回应和 `until` 说停为止：交回之间推来的。
async fn through(
    client: &mut Client,
    id: &str,
    method: &str,
    params: Value,
    until: impl Fn(&Value) -> bool,
) -> Vec<Value> {
    let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    client.line(&request.to_string()).await;
    let mut pushed = Vec::new();
    let (mut replied, mut done) = (false, false);
    while !(replied && done) {
        let next = client.next().await.expect("没断开");
        if next["id"] == json!(id) {
            replied = true;
            continue;
        }
        done |= until(&next);
        pushed.push(next);
    }
    pushed
}

fn statuses(pushed: &[Value]) -> Vec<&Value> {
    pushed
        .iter()
        .filter(|push| push["method"] == "view.status")
        .map(|push| &push["params"]["status"])
        .collect()
}

fn idle(push: &Value) -> bool {
    push["method"] == "view.status" && push["params"]["status"]["state"] == "idle"
}

#[tokio::test]
async fn the_subscription_carries_the_whole_status() {
    let home = Home::new();
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    let session = client.create("c1", "~").await;
    let reply = subscribe_view(&mut client, &session).await;
    let status = &reply["result"]["status"];
    assert_eq!(status["state"], "idle", "{reply}");
    assert!(status["context"].is_object(), "{status}");
    assert!(status["usage"].is_object(), "{status}");
    assert!(status["permission"].is_object(), "{status}");
    assert!(status["workspace"]["cwd"].is_string(), "{status}");
    assert_eq!(status["todos"], json!([]));
    assert_eq!(status["jobs"], json!([]));
    assert_eq!(status["preset"], reply["result"]["preset"]);
}

#[tokio::test]
async fn a_turn_runs_and_comes_back_idle_with_usage() {
    let home = Home::new();
    let mut client = Client::connect(home.core(&Script::new([Play::Says("好。")])));
    client.hello().await;
    let session = client.create("c1", "~").await;
    let reply = subscribe_view(&mut client, &session).await;
    let before = reply["result"]["status"]["usage"]["requests"].clone();
    let pushed = through(
        &mut client,
        "s1",
        "session.send",
        json!({"session": session, "text": "hi"}),
        idle,
    )
    .await;
    let seen = statuses(&pushed);
    assert!(
        seen.iter()
            .any(|status| status["state"] == "running" && status["since"].is_string()),
        "{seen:#?}"
    );
    let last = seen.last().expect("推过状态");
    assert_eq!(last["state"], "idle");
    assert!(last.get("since").is_none(), "{last}");
    assert_ne!(last["usage"]["requests"], before, "用量跟着变：{last}");
    for pair in seen.windows(2) {
        assert_ne!(pair[0], pair[1], "没变的不推");
    }
}

#[tokio::test]
async fn a_permission_change_is_pushed() {
    let home = Home::new();
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    let session = client.create("c1", "~").await;
    let reply = subscribe_view(&mut client, &session).await;
    assert_eq!(reply["result"]["status"]["permission"]["level"], "full");
    let pushed = through(
        &mut client,
        "p1",
        "session.set_permission_level",
        json!({"session": session, "read_only": true}),
        |push| push["method"] == "view.status",
    )
    .await;
    let last = statuses(&pushed).pop().expect("推了状态");
    assert_eq!(last["permission"]["read_only"], true, "{last}");
}

#[tokio::test]
async fn the_persona_and_preset_are_the_sessions() {
    let home = Home::new();
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    let session = client.create_as("c1", "~", "engineer").await;
    let reply = subscribe_view(&mut client, &session).await;
    let status = &reply["result"]["status"];
    assert_eq!(status["persona"], "engineer", "{reply}");
    assert_eq!(status["preset"], reply["result"]["preset"]);
    assert_ne!(status["persona"], status["preset"]);
}

/// 无工具的会话（施工 P-16 下补，网页实测）：会话状态同会话列表，`preset` 是 null、带 `no_tools: true`，不写空字；开的时候就是的、
/// 中途换成的都一样。
#[tokio::test]
async fn a_no_tools_session_says_so_like_the_list() {
    let home = Home::new();
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    let opened = client
        .call("c1", "session.create", json!({"cwd": "~", "preset": null}))
        .await;
    let session = opened["result"]["session"]
        .as_str()
        .expect("造出来了")
        .to_string();
    let reply = subscribe_view(&mut client, &session).await;
    let status = &reply["result"]["status"];
    assert_eq!(
        (&status["preset"], &status["no_tools"]),
        (&Value::Null, &json!(true)),
        "{status}"
    );
    let other = client.create("c2", "~").await;
    client
        .call(
            "k1",
            "session.configure",
            json!({"session": other, "preset": null}),
        )
        .await;
    let reply = subscribe_view(&mut client, &other).await;
    let status = &reply["result"]["status"];
    assert_eq!(
        (&status["preset"], &status["no_tools"]),
        (&Value::Null, &json!(true)),
        "{status}"
    );
}

/// 复现 view.status.context.used 与 session.context.used 脱节：
/// 回合撤回（`session.revert`）后，`session.context` 按内核当前历史重算，
/// `view.status.context.used` 必须同步，不能滞留在撤回前的大数值上。
#[tokio::test]
async fn status_context_used_stays_in_sync_with_session_context_after_revert() {
    let home = Home::new();
    let script = Script::new([Play::Says("第一轮回复。")]).reports(500_000);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    subscribe_view(&mut client, &session).await;
    let pushed = through(
        &mut client,
        "s1",
        "session.send",
        json!({"session": session, "text": "hello world"}),
        idle,
    )
    .await;
    let before = statuses(&pushed).pop().expect("推过状态");
    assert_eq!(before["context"]["used"], json!(500_000), "{before}");

    let reverted = client
        .call("r1", "session.revert", json!({"session": session}))
        .await;
    assert!(reverted.get("error").is_none(), "{reverted}");

    let sub = subscribe_view(&mut client, &session).await;
    let after_status = &sub["result"]["status"];
    let after_context = client
        .call("ctx1", "session.context", json!({"session": session}))
        .await;
    assert_eq!(
        after_status["context"]["used"], after_context["result"]["used"],
        "撤回后 view.status.context.used 必须与 session.context.used 一致：{after_status} vs {after_context}"
    );
}
