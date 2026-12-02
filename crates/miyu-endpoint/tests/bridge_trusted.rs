//! 桥担保的可信的人、直接叫她的（施工 SEC-9，`internal/blueprint/venues.md`「`session.send` 的 `as`」「照记下的几条开一轮」）：
//! 平台桥在 `as` 里写 `trusted` 的，群会话里记成外部身份带 `trusted`；对应表里的主人照旧带 `owner`；不是布尔的 `bad_params`、
//! 什么都不记。`session.respond` 收 `direct`，不是布尔的 `bad_params`。人的头碰不到关着的群会话，写了 `trusted` 也一样
//! `session_not_found`：能写 `as` 进去的只有接这个平台的桥。

use serde_json::json;

use miyu_kernel::event::Body;
use miyu_kernel::origin::By;
use miyu_session::testkit::{Play, Script};
use miyu_store::log::read_events;

use crate::support::extensions::*;
use crate::support::served::{replies, served_core};
use crate::support::*;

#[tokio::test]
async fn the_bridge_vouches_for_whom_it_trusts_and_nobody_else_can() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "bot");
    let checked = home.work.join("trusted-checked");
    let heard = |n: u32, who: &str| {
        format!(
            r#"ask:session.send:{{"session":"{{session}}","text":"跑一下","as":{who},"venue":{{"msg":"{n}","ambient":true}}}}"#
        )
    };
    install_serving(
        &home,
        "bot",
        &program.name(),
        &steps(&[
            &step,
            "hello",
            r#"ask:venue.session:{"venue":"qq:group:1","kind":"group"}"#,
            &heard(1, r#"{"external":"qq:20001","trusted":true}"#),
            &heard(2, r#"{"external":"qq:20002"}"#),
            &heard(3, r#"{"external":"qq:10001"}"#),
            &heard(4, r#"{"external":"qq:20003","trusted":"yes"}"#),
            r#"ask:session.respond:{"session":"{session}","to":[2],"direct":true}"#,
            r#"ask:session.respond:{"session":"{session}","to":[3],"direct":"yes"}"#,
            &format!("pause:{}", checked.display()),
            "wait",
        ]),
        "always",
        true,
    );
    let core = served_core(&home, &Script::new([Play::Says("好。")]));
    let got = replies(&path, 8).await;
    let session = got[1]["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{got:?}"))
        .to_string();
    assert_eq!(
        got[2]["result"]["events"],
        json!([2]),
        "头一句是第 2 条，下面照它开一轮：{got:?}"
    );
    assert_eq!(reason(&got[5]), Some("bad_params"), "{got:?}");
    assert!(got[6].get("error").is_none(), "收 direct：{got:?}");
    assert_eq!(reason(&got[7]), Some("bad_params"), "{got:?}");
    let groups = dir(&home, &session);
    until_turns_in(&groups, 1).await;
    let speakers: Vec<(String, bool, bool)> = read_events(&groups)
        .expect("读得了")
        .into_iter()
        .filter(|event| matches!(event.body, Body::MessageUser(_)))
        .filter_map(|event| match event.by {
            By::External(external) => Some((
                external.id.as_str().to_string(),
                external.owner,
                external.trusted,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        speakers,
        [
            ("qq:20001".to_string(), false, true),
            ("qq:20002".to_string(), false, false),
            ("qq:10001".to_string(), true, false),
        ],
        "写错的什么都没记"
    );
    // 人的头碰不到关着的群会话：写了 `trusted`、拿对应表里的号也一样。
    let mut client = Client::connect(core.clone());
    client.hello().await;
    for (id, method, params) in [
        (
            "g1",
            "session.send",
            json!({"session": session, "text": "跑一下", "as": {"external": "qq:10001", "trusted": true}}),
        ),
        (
            "g2",
            "session.respond",
            json!({"session": session, "to": [3], "direct": true}),
        ),
    ] {
        let reply = client.call(id, method, params).await;
        assert_eq!(
            reason(&reply),
            Some("session_not_found"),
            "{method}：{reply}"
        );
    }
    std::fs::write(&checked, "").expect("写得进");
}
