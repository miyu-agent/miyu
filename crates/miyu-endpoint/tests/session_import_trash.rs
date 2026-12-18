//! 导入原始包与回收处同编号旧条目的交互（`internal/blueprint/store.md`「导入原始包」第 3 条）：
//! - 无损重导清理回收处旧条目后可再次删除；
//! - 回收处含更新回合时拒绝旧包导入；
//! - 清理旧条目之前把 `attachments/` 挪回原会话目录，附件路径不断；
//! - 已经两处并存的数据根重导同一个包时清理回收处旧条目，随后 `session.delete` 成功。

use serde_json::json;

use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};

use crate::support::*;

/// 在 `home` 里跑一轮并导出成原始包，交回会话编号和包路径。
async fn exported(home: &Home, name: &str) -> (String, std::path::PathBuf) {
    let script = Script::new([Play::Says("好。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client.create("c1", "~").await;
    client.say("s1", &session, "旧的一句话").await;
    home.until_turns(&session, 1).await;
    let out = home.work.join(name);
    let reply = client
        .call(
            "e1",
            "session.export",
            json!({"session": session, "format": "bundle", "to": {"path": out}}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    (session, out)
}

#[tokio::test]
async fn importing_a_deleted_session_clears_trash_and_allows_deleting_again() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source, "reimport.zip").await;
    let script = Script::new([]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;

    let first_import = client
        .call("i1", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(first_import["result"]["sessions"], json!([session]));

    let first_delete = client
        .call("d1", "session.delete", json!({"session": session}))
        .await;
    assert_eq!(first_delete["result"], json!({}), "{first_delete}");
    let trashed = target.root.trashed_sessions().join(&session);
    assert!(trashed.exists(), "第一次删除应移入回收处");

    let second_import = client
        .call("i2", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(second_import["result"]["sessions"], json!([session]));
    assert!(!trashed.exists(), "重新导回同编号会话应清掉回收处旧条目");

    let second_delete = client
        .call("d2", "session.delete", json!({"session": session}))
        .await;
    assert_eq!(second_delete["result"], json!({}), "{second_delete}");
    assert!(trashed.exists(), "第二次删除应成功移入回收处");
}

#[tokio::test]
async fn importing_an_older_bundle_refuses_when_trash_has_newer_turns() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source, "older.zip").await;
    let script = Script::new([Play::Says("后续一轮。")]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;

    let first_import = client
        .call("i1", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(first_import["result"]["sessions"], json!([session]));

    // 导回后继续聊一轮再删掉：回收处里保存着比旧导出包更新的记录。
    client.say("m1", &session, "再补一轮").await;
    target.until_turns(&session, 2).await;
    let deleted = client
        .call("d1", "session.delete", json!({"session": session}))
        .await;
    assert_eq!(deleted["result"], json!({}), "{deleted}");
    let trashed = target.root.trashed_sessions().join(&session);
    assert!(trashed.exists());

    // 再导旧包应被拒绝，且回收处的新记录原样保留。
    let refused = client
        .call("i2", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(
        refused["error"]["data"]["reason"],
        json!("session_exists"),
        "旧包不应静默覆盖更新的回收处条目：{refused}"
    );
    assert!(trashed.exists(), "回收处的新记录应原样保留");
    assert!(
        !target
            .root
            .session_dir(&SessionId::parse(&session).expect("合写法"))
            .exists(),
        "被拒绝后 sessions/ 不应落盘"
    );
}

#[tokio::test]
async fn importing_a_deleted_session_preserves_attachments_at_original_path() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source, "with_attachment.zip").await;
    let script = Script::new([]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;

    let first_import = client
        .call("i1", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(first_import["result"]["sessions"], json!([session]));

    // 往会话目录写入一个落盘附件文件，再删掉会话（附件随之进回收处）。
    let id = SessionId::parse(&session).expect("合写法");
    let attachment = miyu_store::attachments::keep(
        &miyu_store::attachments::dir(&target.root, &id),
        "screenshot.png",
        "image/png",
        b"fake-png-bytes",
    )
    .expect("附件写得进");
    assert!(attachment.exists());

    let deleted = client
        .call("d1", "session.delete", json!({"session": session}))
        .await;
    assert_eq!(deleted["result"], json!({}), "{deleted}");
    assert!(!attachment.exists(), "删会话后原路径上暂时没有");
    assert!(
        target
            .root
            .trashed_sessions()
            .join(&session)
            .join("attachments")
            .join("screenshot.png")
            .exists(),
        "附件应跟着进了回收处"
    );

    // 导回同一个包后，回收处旧条目被清掉，附件文件应挪回原路径。
    let reimported = client
        .call("i2", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(reimported["result"]["sessions"], json!([session]));
    assert!(
        !target.root.trashed_sessions().join(&session).exists(),
        "回收处旧条目应已清理"
    );
    assert_eq!(
        std::fs::read(&attachment).expect("附件应在原路径上"),
        b"fake-png-bytes"
    );
}

#[tokio::test]
async fn importing_a_coexisting_session_clears_stale_trash_and_allows_deleting() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source, "coexist.zip").await;
    let script = Script::new([]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;

    let first_import = client
        .call("i1", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(first_import["result"]["sessions"], json!([session]));

    // 人为造出两处并存状态（模拟旧版本留下的脏数据根）：把当前会话目录拷一份到回收处。
    let id = SessionId::parse(&session).expect("合写法");
    let active = target.root.session_dir(&id);
    let trashed = target.root.trashed_sessions().join(&session);
    std::fs::create_dir_all(&trashed).expect("建得了");
    for entry in std::fs::read_dir(&active).expect("读得出") {
        let entry = entry.expect("读得出");
        if entry.file_type().expect("读得出").is_file() {
            std::fs::copy(entry.path(), trashed.join(entry.file_name())).expect("拷得了");
        }
    }
    std::fs::write(trashed.join("deleted_at"), "2026-09-29T12:00:00.000Z\n").expect("写得进");
    assert!(active.exists() && trashed.exists());

    // 再导入同一个包走 present 分支，应清理回收处旧条目，随后 session.delete 成功。
    let reimported = client
        .call("i2", "session.import", json!({"path": bundle}))
        .await;
    assert_eq!(reimported["result"]["sessions"], json!([]), "{reimported}");
    assert_eq!(
        reimported["result"]["present"],
        json!([session]),
        "{reimported}"
    );
    assert!(!trashed.exists(), "两处并存重导后应清理回收处旧条目");

    let deleted = client
        .call("d1", "session.delete", json!({"session": session}))
        .await;
    assert_eq!(deleted["result"], json!({}), "{deleted}");
    assert!(trashed.exists(), "清理后再次删除应成功移入回收处");
}
