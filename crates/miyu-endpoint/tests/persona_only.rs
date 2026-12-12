//! 新会话的 system 只留人格（施工 SF-2，`internal/construction/SF-2-system只留人格.md`）：「关于你」不进 system，是第一条 user
//! 里最前的事实 `profile`，照预设的「用户身份」开关；换成关着它的预设不注入也不说，再换回来不重发。「无功能」下写了「关于你」的
//! 新会话见 `preset_nothing.rs`，带场所说明的子会话、群会话见 `miyu-session` 的 `persona_only.rs`。

use serde_json::json;

use miyu_kernel::event::Body;
use miyu_kernel::origin::By;
use miyu_kernel::request::Request;
use miyu_session::testkit::{Play, Script};

use crate::support::*;

/// 「关于你」那一块，作为事实时以一个换行结尾。
const BLOCK: &str = "<user>\nname: 小林\n</user>\n";

/// 日志里内核注入的事实的类别，照先后。
fn injected(home: &Home, session: &str) -> Vec<String> {
    home.log(session)
        .into_iter()
        .filter(|event| event.by == By::Kernel)
        .filter_map(|event| match event.body {
            Body::ContextInjected(fact) => Some(fact.kind.as_str().to_string()),
            _ => None,
        })
        .collect()
}

/// 第一条 user 的字块。
fn first_user(request: &Request) -> Vec<String> {
    let miyu_kernel::request::Message::User { blocks } = &request.messages[0] else {
        panic!("第一条是 user：{request:?}");
    };
    blocks
        .iter()
        .filter_map(|block| match block {
            miyu_kernel::block::Block::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect()
}

/// 换预设：`session.configure`，等它答。
async fn configure(client: &mut Client, id: &str, session: &str, preset: &str) {
    let reply = client
        .call(
            id,
            "session.configure",
            json!({"session": session, "preset": preset}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
}

#[tokio::test]
async fn the_profile_is_a_fact_that_follows_the_preset_switch() {
    let home = Home::new();
    home.write("etc/config.toml", "[profile]\nname = \"小林\"\n");
    home.write(
        "root/presets/noprofile.toml",
        "[preset]\nname = { en = \"Test\" }\n\n[features]\nenv-profile = false\n",
    );
    let script = Script::new([Play::Says("一。"), Play::Says("二。"), Play::Says("三。")]);
    let items = [
        miyu_endpoint::settings::PresetSettings::ITEMS,
        miyu_session::switches::ITEMS,
    ]
    .concat();
    let mut client = Client::connect(home.core_with_items(&script, None, &[], &items));
    client.hello().await;
    let cwd = home.work.to_string_lossy().into_owned();
    let session = client
        .create_with(
            "c",
            json!({"cwd": cwd, "persona": "engineer", "preset": "full"}),
        )
        .await;
    client.say("s1", &session, "一").await;
    home.until_turns(&session, 1).await;
    let first = script.requests()[0].1.clone();
    assert!(!first.system.contains("<user>"), "{}", first.system);
    let texts = first_user(&first);
    assert_eq!(
        texts.first().map(String::as_str),
        Some(BLOCK),
        "「关于你」排在最前：{texts:?}"
    );
    assert_eq!(texts.last().map(String::as_str), Some("一"), "人的话最后");

    configure(&mut client, "p1", &session, "noprofile").await;
    client.say("s2", &session, "二").await;
    home.until_turns(&session, 2).await;
    configure(&mut client, "p2", &session, "full").await;
    client.say("s3", &session, "三").await;
    home.until_turns(&session, 3).await;
    let kinds = injected(&home, &session);
    assert_eq!(
        kinds.iter().filter(|kind| *kind == "profile").count(),
        1,
        "关了不说、再开不重发：{kinds:?}"
    );
    let all = format!("{:?}", script.requests()[2].1);
    assert!(!all.contains("turned off"), "没有关闭那一句：{all}");
}
