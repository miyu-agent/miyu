//! `venue.session` 找回时照「场所加关不关」（施工 VL-3，`internal/blueprint/venues.md`「对外的样子」）：同一个场所里关着的、
//! 没关起来的各有一个时，这次该不关的不拿关着的那个，该关的不拿没关起来的那个，找不到一样的就新造。关着的那个（例如对方
//! 后来才写进对应表以前留下的、几乎是空的会话）原样留着：不删、不挡新会话，人的头删不了它（`session_not_found`，场所会话的
//! 删归桥）。主人把没关起来的那个删了，再找也不拿关着的顶上，另造一个没关起来的。

use serde_json::json;

use miyu_kernel::event::Body;
use miyu_session::testkit::Script;

use crate::support::extensions::*;
use crate::support::served::{replies, served_core_with};
use crate::support::venues::BINDINGS;
use crate::support::*;

/// 场所 `qq:private:10001` 的私聊、对方报成 `peer`：对应表里的 `qq:10001` 不关，别的关起来。
fn open(peer: &str) -> String {
    let params = json!({"venue": "qq:private:10001", "kind": "private", "peer": peer});
    format!("ask:venue.session:{params}")
}

/// 回应 `reply` 的会话编号、是不是新造的。
fn found(reply: &serde_json::Value) -> (String, bool) {
    let result = &reply["result"];
    let session = result["session"]
        .as_str()
        .unwrap_or_else(|| panic!("有编号：{reply}"))
        .to_string();
    let created = result["created"]
        .as_bool()
        .unwrap_or_else(|| panic!("有 created：{reply}"));
    (session, created)
}

/// 会话 `session` 造的时候记的关不关，和有没有人说过话。
fn shut_and_said(home: &Home, session: &str) -> (bool, bool) {
    let log = home.log(session);
    let Body::SessionCreated(created) = &log[0].body else {
        panic!("第一条是 session.created");
    };
    let said = log
        .iter()
        .any(|event| matches!(event.body, Body::MessageUser(_)));
    (created.confined, said)
}

#[tokio::test]
async fn a_venue_session_is_found_again_only_when_confinement_matches() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "bot");
    let deleted = home.work.join("unconfined-deleted");
    let stranger = open("qq:20002");
    let owner = open("qq:10001");
    install_serving(
        &home,
        "bot",
        &program.name(),
        &steps(&[
            &step,
            "hello",
            &stranger,
            &owner,
            &stranger,
            &owner,
            &format!("pause:{}", deleted.display()),
            &owner,
            &stranger,
            "wait",
        ]),
        "always",
        true,
    );
    let core = served_core_with(&home, &Script::new([]), BINDINGS);
    let got = replies(&path, 5).await;
    assert!(got[0].get("result").is_some(), "握手成了：{got:?}");

    let (shell, made) = found(&got[1]);
    assert!(made, "{got:?}");
    assert_eq!(
        shut_and_said(&home, &shell),
        (true, false),
        "关着、没人说过话"
    );
    let (unconfined, made) = found(&got[2]);
    assert!(made, "该不关的不拿关着的那个，新造：{got:?}");
    assert_ne!(unconfined, shell);
    assert_eq!(
        shut_and_said(&home, &unconfined),
        (false, false),
        "没关起来"
    );
    assert_eq!(found(&got[3]), (shell.clone(), false), "该关的找回关着的");
    assert_eq!(
        found(&got[4]),
        (unconfined.clone(), false),
        "该不关的找回没关起来的"
    );

    // 人的头删得了没关起来的那个（主人本人的私聊），关着的那个碰不到。
    let mut client = Client::connect(core.clone());
    client.hello().await;
    let gone = client
        .call("d1", "session.delete", json!({"session": unconfined}))
        .await;
    assert!(gone["result"].is_object(), "{gone}");
    let kept = client
        .call("d2", "session.delete", json!({"session": shell}))
        .await;
    assert_eq!(reason(&kept), Some("session_not_found"), "{kept}");
    std::fs::write(&deleted, "").expect("写得进");

    let got = replies(&path, 7).await;
    let (again, made) = found(&got[5]);
    assert!(made, "删了以后另造，不拿关着的顶上：{got:?}");
    assert_ne!(again, shell);
    assert_ne!(again, unconfined);
    assert_eq!(shut_and_said(&home, &again), (false, false));
    assert_eq!(found(&got[6]), (shell.clone(), false), "关着的原样留着");
    assert_eq!(shut_and_said(&home, &shell), (true, false));
}
