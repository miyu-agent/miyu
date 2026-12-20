//! 删了的会话导回来（施工 TRI-1，`internal/blueprint/store.md`「导入原始包」第 5、6 条）：真核心走一遍。删后导回同一个包，
//! 回收处的旧条目收掉、附件挪回，能再删；导回比回收处旧的包拒 `session_exists`，回收处一个字节不动；数据根里早就两处并存的，
//! 回收处的是活动会话开头的导入时收掉，不是的不动。

use std::path::{Path, PathBuf};

use serde_json::json;

use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};

use crate::support::deleting::*;
use crate::support::*;

/// 会话目录 `dir` 里的各段：段名、原文。
fn segments(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .expect("读得了")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".jsonl"))
        .map(|name| {
            let bytes = std::fs::read(dir.join(&name)).expect("读得出");
            (name, bytes)
        })
        .collect();
    found.sort();
    found
}

fn place(home: &Home, session: &str) -> PathBuf {
    home.root
        .session_dir(&SessionId::parse(session).expect("合写法"))
}

/// 导出会话 `session` 到 `home.work` 下的 `name`。
async fn export(client: &mut Client, home: &Home, session: &str, name: &str) -> PathBuf {
    let out = home.work.join(name);
    let reply = client
        .call(
            &format!("e-{name}"),
            "session.export",
            json!({"session": session, "format": "bundle", "to": {"path": out}}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    out
}

async fn import(client: &mut Client, id: &str, bundle: &Path) -> serde_json::Value {
    client
        .call(id, "session.import", json!({"path": bundle}))
        .await
}

#[tokio::test]
async fn a_deleted_session_imported_back_leaves_the_trash_brings_attachments_and_deletes_again() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    client.say("s1", &session, "删了还要导回来").await;
    home.until_turns(&session, 1).await;
    let bundle = export(&mut client, &home, &session, "back.zip").await;
    // 贴过的截图落在会话目录的 `attachments/` 里，跟着进回收处；包里不带它。
    let attachments = place(&home, &session).join("attachments");
    std::fs::create_dir_all(&attachments).expect("建得了");
    std::fs::write(attachments.join("截图 一.png"), "图的字节").expect("写得进");
    let (_, reply) = delete(&mut client, "d1", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    assert!(trashed(&home, &session).exists());

    let reply = import(&mut client, "i1", &bundle).await;
    assert_eq!(reply["result"]["sessions"], json!([session]), "{reply}");
    assert!(!trashed(&home, &session).exists(), "回收处的旧条目收掉了");
    assert_eq!(
        std::fs::read_to_string(attachments.join("截图 一.png")).expect("挪回来了"),
        "图的字节"
    );
    let (_, reply) = delete(&mut client, "d2", &session).await;
    assert_eq!(reply["result"], json!({}), "再删删得掉：{reply}");
    assert!(!in_place(&home, &session));
    assert!(
        trashed(&home, &session)
            .join("attachments")
            .join("截图 一.png")
            .exists()
    );
}

#[tokio::test]
async fn an_older_bundle_than_the_trashed_copy_is_refused_and_the_trash_untouched() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。"), Play::Says("又说了一句。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    client.say("s1", &session, "导出之前").await;
    home.until_turns(&session, 1).await;
    let bundle = export(&mut client, &home, &session, "old.zip").await;
    client.say("s2", &session, "导出以后又聊了").await;
    home.until_turns(&session, 2).await;
    let (_, reply) = delete(&mut client, "d1", &session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
    let before = segments(&trashed(&home, &session));

    let reply = import(&mut client, "i1", &bundle).await;
    assert_eq!(
        reply["error"]["data"]["reason"],
        json!("session_exists"),
        "{reply}"
    );
    assert!(!in_place(&home, &session), "什么都不落盘");
    assert_eq!(segments(&trashed(&home, &session)), before, "回收处不动");
    assert_eq!(listed(&mut client, "l1").await, Vec::<String>::new());
}

#[tokio::test]
async fn sessions_already_in_both_places_heal_only_when_the_trash_is_the_start() {
    let home = Home::new();
    let script = Script::new([
        Play::Says("好。"),
        Play::Says("也好。"),
        Play::Says("回收处才有的一句。"),
    ]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let (same, newer) = (
        client.create("c1", "~").await,
        client.create("c2", "~").await,
    );
    client.say("s1", &same, "两处一样").await;
    home.until_turns(&same, 1).await;
    client.say("s2", &newer, "回收处的更新").await;
    home.until_turns(&newer, 1).await;
    let same_bundle = export(&mut client, &home, &same, "same.zip").await;
    let newer_bundle = export(&mut client, &home, &newer, "newer.zip").await;
    let exported = segments(&place(&home, &newer));
    client.say("s3", &newer, "导出以后").await;
    home.until_turns(&newer, 2).await;
    for (n, session) in [&same, &newer].into_iter().enumerate() {
        let (_, reply) = delete(&mut client, &format!("d{n}"), session).await;
        assert_eq!(reply["result"], json!({}), "{reply}");
    }
    // 原来的毛病：导回来的落在原处，回收处的也留着。
    let restore = |session: &str, from: Vec<(String, Vec<u8>)>| {
        let dir = place(&home, session);
        std::fs::create_dir_all(&dir).expect("建得了");
        for (name, bytes) in from {
            std::fs::write(dir.join(name), bytes).expect("写得进");
        }
    };
    restore(&same, segments(&trashed(&home, &same)));
    restore(&newer, exported);
    let newer_trash = segments(&trashed(&home, &newer));

    let reply = import(&mut client, "i1", &same_bundle).await;
    assert_eq!(reply["result"]["present"], json!([same]), "{reply}");
    assert!(!trashed(&home, &same).exists(), "回收处的是开头：收掉");
    let reply = import(&mut client, "i2", &newer_bundle).await;
    assert_eq!(reply["result"]["present"], json!([newer]), "{reply}");
    assert_eq!(
        segments(&trashed(&home, &newer)),
        newer_trash,
        "回收处的比活动的多：不动"
    );
}
