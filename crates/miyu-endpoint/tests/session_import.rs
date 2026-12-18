//! 导入原始包（施工 SE-1 下，`internal/blueprint/protocol.md`「`session.import`」）：真核心走一遍。一个数据根导出、另一个导入，
//! 日志一个字节不差；存档在会话列表里标出来、改它的方法回 `archived`、读的照常；重导是空操作；传上来的、本机路径两种都认；
//! 坏包、参数不对的拒。

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Once, Play, Script};

use crate::support::*;

/// 在 `home` 里跑一轮，导出到 `home.work` 下的 `name`，交回会话编号和包的位置。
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

fn segment(home: &Home, session: &str) -> Vec<u8> {
    let dir = home
        .root
        .session_dir(&SessionId::parse(session).expect("合写法"));
    std::fs::read(dir.join("000000000001.jsonl")).expect("读得出")
}

async fn listed(client: &mut Client, session: &str) -> Value {
    let reply = client.call("l", "session.list", json!({})).await;
    reply["result"]["sessions"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .iter()
        .find(|item| item["session"] == json!(session))
        .cloned()
        .unwrap_or_else(|| panic!("列得出 {session}：{reply}"))
}

#[tokio::test]
async fn an_archive_reads_like_any_session_but_cannot_be_driven() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source, "one.zip").await;
    let script = Script::new([Play::Says("不该开这一轮。")]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;
    let reply = client
        .call(
            "i1",
            "session.import",
            json!({"path": bundle, "archive": true}),
        )
        .await;
    assert_eq!(reply["result"]["sessions"], json!([session]), "{reply}");
    assert_eq!(reply["result"]["main"], json!(session));
    assert_eq!(
        segment(&target, &session),
        segment(&source, &session),
        "一个字节不差"
    );
    assert_eq!(listed(&mut client, &session).await["archived"], json!(true));
    // 命令编号别和原来那台机器上的撞：核心照命令编号去重，撞上的交回上一次的回应。
    let said = client
        .call(
            "s1",
            "session.send",
            json!({"session": session, "text": "接着说"}),
        )
        .await;
    assert_eq!(said["error"]["data"]["reason"], json!("archived"), "{said}");
    let revert = client
        .call("r1", "session.revert", json!({"session": session}))
        .await;
    assert_eq!(
        revert["error"]["data"]["reason"],
        json!("archived"),
        "{revert}"
    );
    let prompts = client
        .call("p1", "session.prompts", json!({"session": session}))
        .await;
    assert_eq!(
        prompts["result"]["prompts"][0]["text"],
        json!("旧的一句话"),
        "{prompts}"
    );
    let again = client
        .call(
            "i2",
            "session.import",
            json!({"path": bundle, "archive": true}),
        )
        .await;
    assert_eq!(again["result"]["sessions"], json!([]), "{again}");
    assert_eq!(again["result"]["present"], json!([session]));
}

#[tokio::test]
async fn an_uploaded_bundle_imports_as_a_live_session_unless_asked_otherwise() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported(&source, "two.zip").await;
    let script = Script::new([Play::Says("接上了。")]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;
    let bytes = std::fs::read(&bundle).expect("读得出");
    let put = client
        .call(
            "b1",
            "blob.put",
            json!({"data": STANDARD.encode(&bytes), "name": "two.zip"}),
        )
        .await;
    let blob = put["result"]["blob"]
        .as_str()
        .unwrap_or_else(|| panic!("{put}"))
        .to_string();
    let reply = client
        .call("i1", "session.import", json!({"blob": blob}))
        .await;
    assert_eq!(reply["result"]["sessions"], json!([session]), "{reply}");
    assert!(
        listed(&mut client, &session)
            .await
            .get("archived")
            .is_none()
    );
    // 命令编号别和原来那台机器上的撞：核心照命令编号去重，撞上的交回上一次的回应、不再发。
    let said = client
        .call(
            "after-import",
            "session.send",
            json!({"session": session, "text": "换了台机器接着说"}),
        )
        .await;
    assert!(said.get("error").is_none(), "{said}");
    target.until_turns(&session, 2).await;
}

#[tokio::test]
async fn bad_bundles_and_bad_params_are_refused() {
    let home = Home::new();
    let script = Script::new([]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let junk = home.work.join("junk.zip");
    std::fs::write(&junk, "not a zip").expect("写得进");
    let cases = [
        (json!({"path": junk}), "bad_bundle"),
        (json!({"path": "relative.zip"}), "bad_params"),
        (json!({}), "bad_params"),
        (json!({"path": junk, "blob": "sha256:00"}), "bad_params"),
        (
            json!({"blob": "sha256:0000000000000000000000000000000000000000000000000000000000000000"}),
            "unknown_attachment",
        ),
    ];
    for (n, (params, reason)) in cases.into_iter().enumerate() {
        let reply = client
            .call(&format!("i{n}"), "session.import", params)
            .await;
        assert_eq!(reply["error"]["data"]["reason"], json!(reason), "{reply}");
    }
}

/// 在 `home` 里用带记忆的预设跑一轮并导出，交回会话编号和包的位置。
async fn exported_with_memory(home: &Home, name: &str) -> (String, std::path::PathBuf) {
    let script = Script::new([Play::Says("好。")]);
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = client
        .create_with(
            "c1",
            json!({"cwd": "~", "persona": "engineer", "preset": "full"}),
        )
        .await;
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
async fn archived_session_refuses_background_and_sequential_mutations_and_keeps_reads_allowed() {
    let (source, target) = (Home::new(), Home::new());
    let (archived, bundle) = exported_with_memory(&source, "arch.zip").await;
    let script = Script::new([Play::Says("好。")]).once([
        Once::from(json!({"memories": []}).to_string()),
        Once::from(json!({"keywords": []}).to_string()),
    ]);
    let mut client = Client::connect(target.core(&script));
    client.hello().await;

    let imported = client
        .call(
            "i1",
            "session.import",
            json!({"path": bundle, "archive": true}),
        )
        .await;
    assert!(imported.get("error").is_none(), "{imported}");
    let before = segment(&target, &archived);

    // 后台路（job.stop、/dream）和顺序路（/clear）对只读存档一律回 archived，日志不动、不调模型。
    let stop = client
        .call("j1", "job.stop", json!({"session": archived, "job": "j1"}))
        .await;
    assert_eq!(stop["error"]["data"]["reason"], json!("archived"), "{stop}");

    let clear = client
        .call(
            "k-sync",
            "command.run",
            json!({"session": archived, "text": "/clear"}),
        )
        .await;
    assert_eq!(
        clear["error"]["data"]["reason"],
        json!("archived"),
        "{clear}"
    );

    let dream = client
        .call(
            "k-later",
            "command.run",
            json!({"session": archived, "text": "/dream"}),
        )
        .await;
    assert_eq!(
        dream["error"]["data"]["reason"],
        json!("archived"),
        "{dream}"
    );
    assert!(script.asked().is_empty(), "后台命令不应走到整理记忆");
    assert_eq!(segment(&target, &archived), before, "存档日志不应有新事件");

    // 普通会话：照常走到处理器。
    let live = client
        .create_with(
            "live-c",
            json!({"cwd": "~", "persona": "engineer", "preset": "full"}),
        )
        .await;
    client.say("live-s", &live, "普通会话一句").await;
    target.until_turns(&live, 1).await;

    let live_stop = client
        .call("live-j", "job.stop", json!({"session": live, "job": "j1"}))
        .await;
    assert_eq!(
        live_stop["error"]["data"]["reason"],
        json!("unknown_job"),
        "{live_stop}"
    );
    let live_clear = client
        .call(
            "live-k-sync",
            "command.run",
            json!({"session": live, "text": "/clear"}),
        )
        .await;
    assert!(live_clear.get("error").is_none(), "{live_clear}");
    let live_dream = client
        .call(
            "live-k-later",
            "command.run",
            json!({"session": live, "text": "/dream"}),
        )
        .await;
    assert!(live_dream.get("error").is_none(), "{live_dream}");
    assert!(!script.asked().is_empty(), "普通会话的 /dream 应走到处理器");

    // 读、导出、改标题、删除存档照旧放行。
    let page = client
        .call("vp1", "view.page", json!({"session": archived}))
        .await;
    assert!(page.get("error").is_none(), "{page}");
    let reexport = target.work.join("reexport.zip");
    let exp = client
        .call(
            "ex1",
            "session.export",
            json!({"session": archived, "format": "bundle", "to": {"path": reexport}}),
        )
        .await;
    assert!(exp.get("error").is_none(), "{exp}");
    let renamed = client
        .call(
            "rm1",
            "session.set_meta",
            json!({"session": archived, "title": "旧存档新名"}),
        )
        .await;
    assert!(renamed.get("error").is_none(), "{renamed}");
    let deleted = client
        .call("del1", "session.delete", json!({"session": archived}))
        .await;
    assert!(deleted.get("error").is_none(), "{deleted}");
}

#[tokio::test]
async fn archived_session_preserves_unshaken_and_invisible_error_priority() {
    let (source, target) = (Home::new(), Home::new());
    let (archived, bundle) = exported_with_memory(&source, "prio.zip").await;
    let script = Script::new([]);
    let core = target.core(&script);
    let mut client = Client::connect(std::sync::Arc::clone(&core));
    client.hello().await;
    let imported = client
        .call(
            "i1",
            "session.import",
            json!({"path": bundle, "archive": true}),
        )
        .await;
    assert!(imported.get("error").is_none(), "{imported}");

    // 1. 没握手时，对只读存档发顺序、后台方法都仍先报 hello_first。
    let mut unshaken = Client::connect(std::sync::Arc::clone(&core));
    for (id, method, params) in [
        (
            "u1",
            "session.send",
            json!({"session": archived, "text": "hi"}),
        ),
        ("u2", "job.stop", json!({"session": archived, "job": "j1"})),
        (
            "u3",
            "command.run",
            json!({"session": archived, "text": "/clear"}),
        ),
        (
            "u4",
            "command.run",
            json!({"session": archived, "text": "/dream"}),
        ),
    ] {
        let reply = unshaken.call(id, method, params).await;
        assert_eq!(
            reply["error"]["data"]["reason"],
            json!("hello_first"),
            "{method}: {reply}"
        );
    }

    // 2. 看不见的关着场所会话即使也是只读存档，仍先报 session_not_found（不露存档状态）。
    let group_id = client.create("v1", "~").await;
    let group_dir = target
        .root
        .session_dir(&SessionId::parse(&group_id).expect("合写法"));
    let seg_path = group_dir.join("000000000001.jsonl");
    let raw = std::fs::read_to_string(&seg_path).expect("读得出");
    let mut lines = raw.lines();
    let mut first: Value = serde_json::from_str(lines.next().expect("有首行")).expect("合 JSON");
    first["body"]["venue"] = json!("qq:group:1");
    first["body"]["confined"] = json!(true);
    let mut rewritten = format!("{first}\n");
    for rest in lines {
        rewritten.push_str(rest);
        rewritten.push('\n');
    }
    std::fs::write(&seg_path, rewritten).expect("写得进");
    std::fs::write(
        group_dir.join("imported.json"),
        r#"{"archive":true,"miyu":"","exported":""}"#,
    )
    .expect("写得进");
    let fresh_core = target.core(&script);
    let mut fresh_client = Client::connect(fresh_core);
    fresh_client.hello().await;
    for (id, method, params) in [
        (
            "g1",
            "session.send",
            json!({"session": group_id, "text": "hi"}),
        ),
        ("g2", "job.stop", json!({"session": group_id, "job": "j1"})),
        (
            "g3",
            "command.run",
            json!({"session": group_id, "text": "/clear"}),
        ),
        (
            "g4",
            "command.run",
            json!({"session": group_id, "text": "/dream"}),
        ),
    ] {
        let reply = fresh_client.call(id, method, params).await;
        assert_eq!(
            reply["error"]["data"]["reason"],
            json!("session_not_found"),
            "{method}: {reply}"
        );
    }
}

#[tokio::test]
async fn importing_a_deleted_session_clears_trash_and_allows_deleting_again() {
    let (source, target) = (Home::new(), Home::new());
    let (session, bundle) = exported_with_memory(&source, "reimport.zip").await;
    let script = Script::new([]);
    let core = target.core(&script);
    let mut client = Client::connect(core);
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
    let (session, bundle) = exported_with_memory(&source, "older.zip").await;
    let script = Script::new([Play::Says("后续一轮。")]);
    let core = target.core(&script);
    let mut client = Client::connect(core);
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
