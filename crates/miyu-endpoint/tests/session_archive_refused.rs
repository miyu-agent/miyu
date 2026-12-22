//! 对只读存档，人的头哪些方法先转成普通会话、哪些照旧拒（施工 ARC-2，`internal/blueprint/protocol.md`「办之前过的几道」第 5 条）：
//! 真核心逐个方法走一遍。接着聊的方法都转；参数读不成的不转、`bad_params`；存档里没有正在进行的东西，打断这几样照旧拒 `archived`；
//! 扩展调的、通讯平台的存档照旧拒，标记一格不动；转不成的交回为什么，存档还是存档。转了以后的在 `session_archive_speaks.rs`。

use std::sync::Arc;

use serde_json::{Value, json};

use miyu_session::testkit::{Play, Script};
use miyu_store::bundle::{archived, marked};

use crate::session_unarchive::{mark, place, segment};
use crate::support::extensions::*;
use crate::support::served::{replies, served_core};
use crate::support::*;

fn says(n: usize) -> Script {
    Script::new((0..n).map(|_| Play::Says("好。")))
}

/// 在 `home` 里造 `n` 个说过一轮的本机会话，停下那一份核心，都标成只读存档。
async fn archives(home: &Home, n: usize) -> Vec<String> {
    let core = home.core(&says(n));
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    let mut made = Vec::new();
    for at in 0..n {
        let session = client.create(&format!("c{at}"), "~").await;
        client.say(&format!("s{at}"), &session, "旧的一句话").await;
        home.until_turns(&session, 1).await;
        made.push(session);
    }
    core.stop_sessions().await;
    for session in &made {
        mark(home, session);
    }
    made
}

/// 照 `method` 的参数写上会话：`schedule.add` 写在 `target` 里。
fn aimed(method: &str, session: &str, mut params: Value) -> Value {
    match method {
        "schedule.add" => params["target"] = json!({"session": session}),
        _ => params["session"] = json!(session),
    }
    params
}

/// 人接着聊的方法：能办成的参数、一份读不成的参数（除了会话没有别的格的没有）、存档里没有可办的时候回的原因。
fn continuing() -> Vec<(&'static str, Value, Option<Value>, Option<&'static str>)> {
    let wrong = |params: Value| Some(params);
    vec![
        (
            "session.send",
            json!({"text": "接着说"}),
            wrong(json!({})),
            None,
        ),
        ("session.redo", json!({}), wrong(json!({"text": 1})), None),
        (
            "session.revert",
            json!({}),
            wrong(json!({"turn": "一"})),
            None,
        ),
        (
            "session.unrevert",
            json!({}),
            None,
            Some("nothing_to_unrevert"),
        ),
        (
            "session.compact",
            json!({}),
            wrong(json!({"instructions": 1})),
            Some("nothing_to_compact"),
        ),
        ("session.clear", json!({}), None, None),
        (
            "session.fork",
            json!({}),
            wrong(json!({"seal_after": 0})),
            None,
        ),
        (
            "session.configure",
            json!({"model": null}),
            wrong(json!({"context": "多"})),
            None,
        ),
        (
            "session.set_permission_level",
            json!({"read_only": true}),
            wrong(json!({"level": "workspace"})),
            None,
        ),
        (
            "session.set_workspace",
            json!({"dirs": []}),
            wrong(json!({"cwd": 1})),
            None,
        ),
        (
            "command.run",
            json!({"text": "/clear"}),
            wrong(json!({})),
            None,
        ),
        (
            "schedule.add",
            json!({"when": {"every": 3600}, "prompt": "看看"}),
            wrong(json!({"when": {"every": 3600}})),
            None,
        ),
    ]
}

/// 存档里没有正在进行的东西：人翻看时按一下打断，不该把它转掉。
const NOTHING_RUNNING: [(&str, &str); 6] = [
    ("session.interrupt", r#"{"queued":"send"}"#),
    ("session.withdraw", "{}"),
    ("session.answer", r#"{"call":"c1","decision":"once"}"#),
    ("session.respond", "{}"),
    ("session.set_state", "{}"),
    ("job.stop", r#"{"job":"j1"}"#),
];

#[tokio::test]
async fn every_way_of_going_on_converts_the_archive_first() {
    let home = Home::new();
    let cases = continuing();
    let made = archives(&home, cases.len()).await;
    let core = home.core(&says(20));
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    for ((method, good, wrong, none), session) in cases.into_iter().zip(&made) {
        let dir = place(&home, session);
        let before = (marked(&dir), segment(&home, session));
        if let Some(wrong) = wrong {
            let params = aimed(method, session, wrong);
            let reply = client.call(&format!("w-{method}"), method, params).await;
            assert_eq!(reason(&reply), Some("bad_params"), "{method}：{reply}");
            assert_eq!(
                (marked(&dir), segment(&home, session)),
                before,
                "{method}：参数读不成的不转"
            );
        }
        let params = aimed(method, session, good);
        let reply = client.call(&format!("g-{method}"), method, params).await;
        assert_eq!(reason(&reply), none, "{method}：{reply}");
        assert!(!archived(&dir), "{method}：转了");
        assert!(
            segment(&home, session).starts_with(&before.1),
            "{method}：旧的日志不动"
        );
    }
    core.stop_sessions().await;
}

#[tokio::test]
async fn what_only_acts_on_something_running_is_refused_and_converts_nothing() {
    let home = Home::new();
    let made = archives(&home, 1).await;
    let session = &made[0];
    let before = (marked(&place(&home, session)), segment(&home, session));
    let mut client = Client::connect(home.core(&says(1)));
    client.hello().await;
    // 有头开着看的时候也一样。
    for opened in [false, true] {
        for (method, params) in NOTHING_RUNNING {
            let params = serde_json::from_str(params).expect("是 JSON");
            let id = format!("{method}-{opened}");
            let reply = client
                .call(&id, method, aimed(method, session, params))
                .await;
            assert_eq!(reason(&reply), Some("archived"), "{method}：{reply}");
        }
        let kept = (marked(&place(&home, session)), segment(&home, session));
        assert_eq!(kept, before, "照旧是存档，一个字节不动");
        let reply = client.subscribe("o1", session).await;
        assert!(reply.get("error").is_none(), "{reply}");
    }
}

#[tokio::test]
async fn an_extension_never_converts_one() {
    let home = Home::new();
    let made = archives(&home, 1).await;
    let session = &made[0];
    let before = (marked(&place(&home, session)), segment(&home, session));
    // 批过 `sessions.drive` 的扩展，不是平台桥：碰得到本机的会话。
    let cases: Vec<(&str, Value)> = continuing()
        .into_iter()
        .map(|(method, good, ..)| (method, good))
        // 只给人的两个在能力那一道就拒了。
        .filter(|(method, _)| {
            !["session.set_permission_level", "session.set_workspace"].contains(method)
        })
        .chain([("command.run", json!({"text": "/dream"}))])
        .collect();
    let program = Program::new();
    let (path, step) = record(&home, "helper");
    let mut asks = steps(&[&step, "hello"]);
    asks.extend(
        cases
            .iter()
            .map(|(method, good)| format!("ask:{method}:{}", aimed(method, session, good.clone()))),
    );
    asks.push("wait".to_string());
    install_serving(&home, "helper", &program.name(), &asks, "always", false);
    let core = served_core(&home, &says(1));
    let got = replies(&path, cases.len() + 1).await;
    for ((method, _), reply) in cases.iter().zip(&got[1..]) {
        assert_eq!(reason(reply), Some("archived"), "{method}：{reply}");
    }
    let kept = (marked(&place(&home, session)), segment(&home, session));
    assert_eq!(kept, before, "照旧是存档，一个字节不动");
    core.stop_extensions().await;
}

/// 主人本人的私聊、沙盒关掉了的群（人的头都碰得到）、照常关着的群（碰不到）：存档一个都不转，人、桥都拒。
#[tokio::test]
async fn archives_of_chat_platforms_stay_archives() {
    let home = Home::new();
    let program = Program::new();
    let install = |name: &str, asks: Vec<String>| {
        let (path, step) = record(&home, name);
        let mut all = steps(&[&step, &format!("ids:{name}-"), "hello"]);
        all.extend(asks);
        all.push("wait".to_string());
        install_listed_bridge(&home, ("bot", &program), "qq", Some("qq:10001"), &all);
        path
    };
    let open = |venue: &str, kind: &str, more: &str| {
        format!(r#"ask:venue.session:{{"venue":"{venue}","kind":"{kind}"{more}}}"#)
    };
    let path = install(
        "first",
        vec![
            open("qq:private:10001", "private", r#","peer":"qq:10001""#),
            open("qq:group:1", "group", r#","sandbox":false"#),
            open("qq:group:2", "group", ""),
        ],
    );
    let core = served_core(&home, &says(0));
    let got = replies(&path, 4).await;
    core.stop_extensions().await;
    core.stop_sessions().await;
    let made: Vec<String> = got[1..]
        .iter()
        .map(|reply| {
            let session = reply["result"]["session"].as_str();
            session.unwrap_or_else(|| panic!("{reply}")).to_string()
        })
        .collect();
    let before: Vec<_> = made
        .iter()
        .map(|session| {
            mark(&home, session);
            (marked(&place(&home, session)), segment(&home, session))
        })
        .collect();

    let path = install(
        "second",
        made.iter()
            .map(|session| {
                let said =
                    json!({"session": session, "text": "在吗", "as": {"external": "qq:10001"}});
                format!("ask:session.send:{said}")
            })
            .collect(),
    );
    let core = served_core(&home, &says(1));
    let got = replies(&path, 4).await;
    for reply in &got[1..] {
        assert_eq!(reason(reply), Some("archived"), "桥：{reply}");
    }
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    let mut wrong = Vec::new();
    for (method, good, ..) in continuing() {
        for (at, session) in made.iter().enumerate() {
            // 碰不到的先当没有这个会话；`schedule.add` 的会话不在那一道，不管碰不碰得到都是照存档拒，也没有先转掉。
            let why = match (at, method) {
                (2, "schedule.add") | (0 | 1, _) => "archived",
                _ => "session_not_found",
            };
            let params = aimed(method, session, good.clone());
            let id = format!("{method}-{at}");
            let reply = client.call(&id, method, params).await;
            if reason(&reply) != Some(why) || !archived(&place(&home, session)) {
                wrong.push(format!("{method} {at}，该是 {why}：{reply}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    for (session, before) in made.iter().zip(before) {
        let kept = (marked(&place(&home, session)), segment(&home, session));
        assert_eq!(kept, before, "照旧是存档，一个字节不动");
    }
    core.stop_extensions().await;
}

/// 转不成的交回为什么，不说成「这是存档」：日志第一条坏了的、标记写不进的（多一段读不出来的，数不出末尾是哪一条）。
#[tokio::test]
async fn one_that_cannot_be_converted_says_why_and_stays_an_archive() {
    let home = Home::new();
    let made = archives(&home, 2).await;
    let broken = place(&home, &made[0]).join("000000000001.jsonl");
    std::fs::write(&broken, "{坏了\n").expect("写得进");
    std::fs::create_dir(place(&home, &made[1]).join("999999999999.jsonl")).expect("建得了");
    let mut client = Client::connect(home.core(&says(1)));
    client.hello().await;
    for (session, why) in made.iter().zip(["session_broken", "internal_error"]) {
        let before = marked(&place(&home, session));
        let reply = client.say(&format!("s-{why}"), session, "接着说").await;
        assert_eq!(reason(&reply), Some(why), "{reply}");
        assert_eq!(marked(&place(&home, session)), before, "还是存档");
    }
}
