//! 提示词的同名覆盖（施工 OV-1 中）：`prompts/<路径>` 压着出厂的（施工 SU-3 下），开会话拼 system
//! 时照它；占位不对、不是英文的照出厂的，`check` 报。

use serde_json::json;

use miyu_kernel::event::Body;
use miyu_policy::Snapshot;
use miyu_session::testkit::Script;
use miyu_store::blob::Blobs;

use crate::support::*;

/// 快照里拼好、交给她的字：system，和施工 SF-1 起挪成事实的那几块的原文（核心的几行、几段说明、技能和知识库目录）。
fn prompted(snapshot: &Snapshot) -> String {
    let facts = &snapshot.core.facts;
    [
        Some(&snapshot.system),
        facts.host.as_ref(),
        facts.clicall.as_ref(),
        facts.show.as_ref(),
        facts.hosted.as_ref(),
        snapshot.skills.as_ref(),
        snapshot.knowledge.as_ref(),
        facts.permission_rule.as_ref(),
    ]
    .into_iter()
    .flatten()
    .map(String::as_str)
    .collect::<Vec<_>>()
    .join("\n")
}

/// 会话 `session` 造的时候拼好的字（[`prompted`]）。
fn system(home: &Home, session: &str) -> String {
    let policy = home
        .log(session)
        .iter()
        .find_map(|event| match &event.body {
            Body::SessionCreated(created) => Some(created.policy.clone()),
            _ => None,
        })
        .expect("有快照");
    let bytes = Blobs::new(home.root.blobs())
        .get(&policy)
        .expect("快照在 blob 里");
    prompted(&Snapshot::from_bytes(&bytes).expect("读得懂"))
}

#[tokio::test]
async fn prompt_overrides_go_into_new_sessions_and_bad_ones_are_reported() {
    let home = Home::new();
    home.write(
        "root/prompts/core/agent-version.txt",
        "Always mine {version}.\n",
    );
    home.write("root/prompts/core/machine.txt", "No placeholder here.\n");
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    let session = client.create("c1", "~").await;
    let text = system(&home, &session);
    assert!(text.contains("Always mine "), "自己的：{text}");
    assert!(
        !text.contains("You run in miyu-agent"),
        "出厂的被盖掉了：{text}"
    );

    let checked = client.call("k1", "check", json!({})).await;
    let bad: Vec<&str> = checked["result"]["problems"]
        .as_array()
        .unwrap_or_else(|| panic!("{checked}"))
        .iter()
        .filter(|one| one["code"] == "prompt_override_bad")
        .filter_map(|one| one["file"].as_str())
        .collect();
    assert_eq!(bad.len(), 1, "{checked}");
    assert!(bad[0].ends_with("machine.txt"), "{bad:?}");
}

/// 会话 `session` 现在的快照（最后一次换上的）拼好的字（[`prompted`]）。
pub(crate) fn latest_system(home: &Home, session: &str) -> String {
    let policy = home
        .log(session)
        .iter()
        .filter_map(|event| match &event.body {
            Body::SessionCreated(created) => Some(created.policy.clone()),
            Body::PolicyChanged(changed) => changed.policy.clone(),
            _ => None,
        })
        .next_back()
        .expect("有快照");
    let bytes = Blobs::new(home.root.blobs())
        .get(&policy)
        .expect("快照在 blob 里");
    prompted(&Snapshot::from_bytes(&bytes).expect("读得懂"))
}

/// 载入的会话（核心重启以后）换快照时也照你的覆盖拼：预设的文件改了，下一轮重拼的 system 用上你写的那一份。
#[tokio::test]
async fn a_loaded_session_rebuilds_with_the_owner_s_overrides() {
    let home = Home::new();
    home.write("root/presets/p.toml", "[preset]\nname = { en = \"P\" }\n");
    let session = {
        let mut client = Client::connect(home.core(&Script::new([])));
        client.hello().await;
        client
            .create_with("c1", json!({"cwd": "~", "preset": "p"}))
            .await
    };
    assert!(!latest_system(&home, &session).contains("Mine about "));
    home.write(
        "root/prompts/core/agent-version.txt",
        "Mine about {version}.\n",
    );
    home.write("root/presets/p.toml", "[preset]\nname = { en = \"P2\" }\n");
    let mut client =
        Client::connect(home.core(&Script::new([miyu_session::testkit::Play::Says("嗯。")])));
    client.hello().await;
    client.say("s1", &session, "在吗").await;
    home.until_turns(&session, 1).await;
    let text = latest_system(&home, &session);
    assert!(text.contains("Mine about "), "{text}");
}
