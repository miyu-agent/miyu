//! 自动压缩的会话与全局开关（施工 AC-1）：用真端点走斜杠命令和网页设置写的同一项。

use miyu_session::testkit::Script;
use miyu_tool::Catalog;
use serde_json::{Value, json};

use crate::support::venues::{BINDINGS, configured_core};
use crate::support::*;

async fn command(client: &mut Client, id: &str, session: &str, args: &str) -> Value {
    client
        .call(
            id,
            "command.run",
            json!({"session": session, "text": format!("/auto-compact{args}")}),
        )
        .await
}

fn configured(home: &Home, script: &Script) -> Client {
    Client::connect(home.core_with_items(
        script,
        None,
        &[],
        miyu_session::settings::CompactionSettings::ITEMS,
    ))
}

async fn global(client: &mut Client, id: &str) -> Value {
    client
        .call(id, "config.get", json!({"keys": ["compaction.auto"]}))
        .await["result"]["items"]["compaction.auto"]["value"]
        .clone()
}

#[tokio::test]
async fn auto_compact_session_optout_is_independent_and_survives_loading() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = configured(&home, &script);
    client.hello().await;
    let cwd = home.work.to_str().expect("路径");
    let a = client.create("a", cwd).await;
    let b = client.create("b", cwd).await;
    let reply = command(&mut client, "d", &a, " off").await;
    assert_eq!(reply["result"]["command"], "auto-compact", "{reply}");
    assert_eq!(global(&mut client, "g").await, true);
    let a_disabled = reply["result"]["said"].clone();
    assert_ne!(a_disabled, "");
    let same = command(&mut client, "d2", &a, " off").await;
    assert_eq!(same["result"]["said"], a_disabled);
    assert_eq!(
        home.log(&a)
            .iter()
            .filter(
                |event| matches!(&event.body, miyu_kernel::event::Body::PolicyChanged(changed)
                if changed.auto_compaction_disabled == Some(true))
            )
            .count(),
        1
    );
    let b_before = command(&mut client, "b1", &b, "").await["result"]["said"].clone();

    let reply = command(&mut client, "f", &b, " off all").await;
    assert_eq!(reply["result"]["command"], "auto-compact", "{reply}");
    assert_eq!(global(&mut client, "g1").await, false);
    let b_disabled = command(&mut client, "b2", &b, "").await["result"]["said"].clone();
    assert_ne!(b_before, b_disabled);
    assert_ne!(a_disabled, b_disabled);
    let both = command(&mut client, "a1", &a, "").await;
    let both = &both["result"]["said"];
    assert_ne!(both, &a_disabled);
    assert_ne!(both, &b_disabled);
    assert_ne!(both, &b_before);
    let b_following = command(&mut client, "b3", &b, " on").await;
    assert_eq!(b_following["result"]["command"], "auto-compact");
    assert_eq!(
        command(&mut client, "b4", &b, "").await["result"]["said"],
        b_disabled
    );
    drop(client);

    let mut client = configured(&home, &script);
    client.hello().await;
    assert_eq!(global(&mut client, "g2").await, false);
    let reply = client
        .call(
            "ui",
            "config.set",
            json!({"layer": "system", "changes": [{"key": "compaction.auto", "value": true}]}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(
        command(&mut client, "b5", &b, "").await["result"]["said"],
        b_before
    );
    assert_ne!(
        command(&mut client, "a2", &a, "").await["result"]["said"],
        b_before
    );
    let reply = command(&mut client, "a3", &a, " on").await;
    assert_eq!(reply["result"]["command"], "auto-compact");
    assert_eq!(
        command(&mut client, "a4", &a, "").await["result"]["said"],
        b_before
    );
}

#[tokio::test]
async fn auto_compact_rejects_unknown_arguments_without_writing() {
    let home = Home::new();
    let mut client = configured(&home, &Script::new([]));
    client.hello().await;
    let session = client.create("a", home.work.to_str().expect("路径")).await;
    let before = home.log(&session).len();
    for (id, args) in [("k1", " all"), ("k2", " no all"), ("k3", " off all extra")] {
        let reply = command(&mut client, id, &session, args).await;
        assert_eq!(reply["error"]["data"]["reason"], "bad_params", "{reply}");
    }
    assert_eq!(home.log(&session).len(), before);
    assert_eq!(global(&mut client, "g").await, true);
}

#[tokio::test]
async fn auto_compact_global_refuses_commands_sent_for_external_users() {
    let home = Home::new();
    home.write("etc/config.toml", BINDINGS);
    let mut client = Client::connect(configured_core(&home, &Script::new([]), Catalog::default()));
    client.hello().await;
    let made = client
        .call(
            "v1",
            "venue.session",
            json!({"venue": "qq:private:10001", "kind": "private", "peer": "qq:10001"}),
        )
        .await;
    let session = made["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"));
    let before = home.log(session).len();
    assert_eq!(global(&mut client, "before").await, true);
    let reply = client
        .call(
            "switch",
            "command.run",
            json!({"session": session, "text": "/auto-compact off all", "as": {"external": "qq:10001"}}),
        )
        .await;
    assert_eq!(reason(&reply), Some("owner_only"), "{reply}");
    assert_eq!(home.log(session).len(), before);
    assert_eq!(global(&mut client, "after").await, true);
    assert_eq!(
        std::fs::read_to_string(home.root.path().join("etc/config.toml")).expect("配置"),
        BINDINGS
    );
}
