//! 看和恢复删了的会话（施工 TRI-2，`internal/blueprint/protocol.md` 的 `trash.list`、`trash.restore`）：真核心走一遍。列出来的一项
//! 就是删之前会话列表里的那一项，另加删的时刻、整组的字节、子孙个数，子会话并进组长；恢复以后日志一个字节不变、能接着说话、
//! 搜得到、能再删；有一个同编号的在就整组不动；挪到一半出错，再来一次接着挪完。真删、清空在 `trash_purge.rs`。

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use miyu_kernel::event::{Body, ChildReason};
use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::deleting::*;
use crate::support::memories::{until_found, with_persona};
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

/// 目录 `dir` 里的文件一共多少字节。
fn size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .expect("读得了")
        .map(|entry| entry.expect("读得了"))
        .map(|entry| {
            let found = entry.metadata().expect("看得了");
            if found.is_dir() {
                size(&entry.path())
            } else {
                found.len()
            }
        })
        .sum()
}

/// `session.list` 里会话 `session` 那一项，等它不忙了再取（最多十秒）：一轮的结束先落盘，`busy` 随后才去掉。
async fn active(client: &mut Client, session: &str) -> Value {
    for _ in 0..500 {
        let reply = client.call("a", "session.list", json!({})).await;
        let item = reply["result"]["sessions"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["session"] == session))
            .unwrap_or_else(|| panic!("列表里有 {session}：{reply}"));
        if item.get("busy").is_none() {
            return item.clone();
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("十秒了还忙着：{session}")
}

/// 从会话 `session` 分叉一个支线，说一句 `text`。
async fn branch(home: &Home, client: &mut Client, session: &str, text: &str) -> String {
    let reply = client
        .call("f", "session.fork", json!({"session": session}))
        .await;
    let child = reply["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("分叉得出来：{reply}"))
        .to_string();
    client.say("fs", &child, text).await;
    home.until_turns(&child, 1).await;
    child
}

/// 造一个会话，说一句 `text`。
async fn spoken(home: &Home, client: &mut Client, id: &str, text: &str) -> String {
    let session = client.create(id, "~").await;
    client.say(&format!("{id}-s"), &session, text).await;
    home.until_turns(&session, 1).await;
    session
}

async fn removed(client: &mut Client, session: &str) {
    let (_, reply) = delete(client, "d", session).await;
    assert_eq!(reply["result"], json!({}), "{reply}");
}

async fn restore(client: &mut Client, session: &str) -> Value {
    client
        .call("r", "trash.restore", json!({"session": session}))
        .await
}

#[tokio::test]
async fn a_group_is_one_item_the_same_as_before_it_was_deleted() {
    let home = Home::new();
    let script = Script::new(["甲。", "支线。", "乙。"].map(Play::Says));
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    assert_eq!(in_trash(&mut client, json!({})).await, [] as [Value; 0]);
    let older = spoken(&home, &mut client, "c1", "把服务器搬到新机器").await;
    let titled = json!({"session": older, "title": "搬家笔记", "pinned": true});
    let reply = client.call("m", "session.set_meta", titled).await;
    assert!(reply.get("error").is_none(), "{reply}");
    let child = branch(&home, &mut client, &older, "先列个清单").await;
    let newer = spoken(&home, &mut client, "c2", "周末吃什么").await;
    let was = [
        active(&mut client, &newer).await,
        active(&mut client, &older).await,
    ];
    removed(&mut client, &older).await;
    // 删的时刻精确到毫秒：错开，先后才定得下来。
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    removed(&mut client, &newer).await;

    let extended = |mut item: Value, children: u64, members: &[&String]| {
        let session = item["session"].as_str().expect("有编号").to_string();
        let at = std::fs::read_to_string(trashed(&home, &session).join("deleted_at"));
        item["deleted_at"] = json!(at.expect("写着删的时刻").trim_end());
        let bytes: u64 = members.iter().map(|one| size(&trashed(&home, one))).sum();
        item["bytes"] = json!(bytes);
        item["children"] = json!(children);
        item
    };
    let [newer_was, older_was] = was;
    let newer_item = extended(newer_was, 0, &[&newer]);
    let older_item = extended(older_was, 1, &[&older, &child]);
    assert_eq!(older_item["title"], "搬家笔记");
    assert_eq!(newer_item["preview"], "周末吃什么");
    let both = [newer_item.clone(), older_item.clone()];
    assert_eq!(in_trash(&mut client, json!({})).await, both, "后删的在前");
    assert_eq!(
        in_trash(&mut client, json!({"limit": 1})).await,
        std::slice::from_ref(&newer_item)
    );
    assert_eq!(
        in_trash(&mut client, json!({"limit": 0})).await,
        [] as [Value; 0]
    );
    assert!(listed(&mut client, "l").await.is_empty(), "不进会话列表");

    // 读不出删的时刻的排最后，不写那一格；日志第一条读不出来的不列。
    std::fs::write(trashed(&home, &newer).join("deleted_at"), "上星期二\n").expect("写得进");
    let broken = home
        .root
        .trashed_sessions()
        .join("01900000-0000-7000-8000-000000000009");
    std::fs::create_dir_all(&broken).expect("建得了");
    std::fs::write(broken.join("000000000001.jsonl"), "不是日志\n").expect("写得进");
    let now = in_trash(&mut client, json!({})).await;
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(now[0], older_item);
    assert_eq!(now[1]["session"], newer.as_str());
    assert_eq!(now[1].get("deleted_at"), None, "{now:?}");
    let bad = client.call("b", "trash.list", json!({"limit": -1})).await;
    assert_eq!(reason(&bad), Some("bad_params"), "{bad}");
}

#[tokio::test]
async fn a_restored_group_is_whole_talks_on_is_found_and_deletes_again() {
    let home = Home::new();
    let script = Script::new([
        Play::Says("记住了，你用 N 卡。"),
        Play::Says("支线里也记着。"),
        Play::Says("还是那张 N 卡。"),
    ]);
    let core = with_persona(&home, &script, Catalog::default());
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    let session = spoken(&home, &mut client, "c1", "我的显卡是 N 卡").await;
    let child = branch(&home, &mut client, &session, "显示器是二十七寸").await;
    let dirs = [&session, &child].map(|one| {
        home.root
            .session_dir(&SessionId::parse(one).expect("合写法"))
    });
    let was = [
        active(&mut client, &session).await,
        active(&mut client, &child).await,
    ];
    until_found(&mut client, json!({"query": "显卡"})).await;
    removed(&mut client, &session).await;
    let kept = [&session, &child].map(|one| segments(&trashed(&home, one)));
    let gone = client
        .call("g", "memory.turns", json!({"query": "显卡"}))
        .await;
    assert_eq!(gone["result"]["turns"], json!([]), "{gone}");
    let mut watcher = Client::connect(core);
    watcher.hello().await;
    let watching = watcher
        .call("w", "subscribe", json!({"stream": "sessions"}))
        .await;
    assert_eq!(watching["result"]["sessions"], json!([]), "{watching}");

    let reply = restore(&mut client, &session).await;
    assert_eq!(
        reply["result"],
        json!({"sessions": [session, child]}),
        "它自己在最前：{reply}"
    );
    for (n, one) in [&session, &child].into_iter().enumerate() {
        assert!(!trashed(&home, one).exists(), "{one}");
        assert_eq!(segments(&dirs[n]), kept[n], "日志一个字节不变");
        assert!(!dirs[n].join("deleted_at").exists());
        assert_eq!(active(&mut client, one).await, was[n], "列表里同删之前");
    }
    let mut pushed = Vec::new();
    while pushed.len() < 2 {
        let next = watcher.next().await.expect("十秒内推了");
        assert_eq!(next["method"], "sessions.changed", "{next}");
        assert!(next["params"]["entry"].is_object(), "{next}");
        let one = next["params"]["session"].as_str().unwrap_or_default();
        if !pushed.contains(&one.to_string()) {
            pushed.push(one.to_string());
        }
    }
    pushed.sort();
    let mut both = [session.clone(), child.clone()];
    both.sort();
    assert_eq!(pushed, both, "各报一次会话列表的变化");
    // 没人打开过，照样搜得到：在后台接回去的。
    let found = until_found(&mut client, json!({"query": "显卡"})).await;
    assert_eq!(found[0]["session"], session.as_str(), "{found:?}");
    let found = until_found(&mut client, json!({"query": "二十七寸"})).await;
    assert_eq!(found[0]["session"], child.as_str(), "{found:?}");

    client.say("s2", &session, "我用的什么显卡").await;
    home.until_turns(&session, 2).await;
    let (_, asked) = script.requests().pop().expect("请求过");
    let text = serde_json::to_string(&asked.messages).expect("写得成");
    assert!(text.contains("我的显卡是 N 卡"), "接着以前的说：{text}");
    let again = restore(&mut client, &session).await;
    assert_eq!(reason(&again), Some("session_not_found"), "{again}");
    removed(&mut client, &session).await;
    let trash = in_trash(&mut client, json!({})).await;
    assert_eq!(trash.len(), 1, "再删得掉：{trash:?}");
    assert_eq!(trash[0]["children"], 1);
}

/// 只恢复组里的一个支线：它回来，父会话还在回收处。支线接着父会话的日志，父会话没回来时打不开；父会话也恢复了就能接着说。
#[tokio::test]
async fn a_child_comes_back_alone_and_a_branch_waits_for_its_parent() {
    let home = Home::new();
    let script = Script::new(["主线。", "支线。", "又接上了。"].map(Play::Says));
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = spoken(&home, &mut client, "c1", "主线的第一句").await;
    let child = branch(&home, &mut client, &session, "支线的第一句").await;
    removed(&mut client, &session).await;
    let reply = restore(&mut client, &child).await;
    assert_eq!(reply["result"], json!({"sessions": [child]}), "{reply}");
    assert_eq!(
        listed(&mut client, "l1").await,
        std::slice::from_ref(&child)
    );
    let left = in_trash(&mut client, json!({})).await;
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["session"], session.as_str());
    assert_eq!(left[0]["children"], 0);
    let send = json!({"session": child, "text": "还接得上吗"});
    let refused = client.call("s1", "session.send", send).await;
    assert_eq!(reason(&refused), Some("session_not_found"), "{refused}");

    let reply = restore(&mut client, &session).await;
    assert_eq!(reply["result"], json!({"sessions": [session]}), "{reply}");
    client.say("s2", &child, "还接得上吗").await;
    home.until_turns(&child, 2).await;
}

#[tokio::test]
async fn one_already_in_place_keeps_the_whole_group_in_the_trash() {
    let home = Home::new();
    let script = Script::new(["主线。", "支线。"].map(Play::Says));
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = spoken(&home, &mut client, "c1", "两处都有的").await;
    let child = branch(&home, &mut client, &session, "支线的第一句").await;
    removed(&mut client, &session).await;
    // 旧版里留下的：回收处有，原处也有。
    let occupied = home
        .root
        .session_dir(&SessionId::parse(&child).expect("合写法"));
    std::fs::create_dir_all(&occupied).expect("建得了");
    for (name, bytes) in segments(&trashed(&home, &child)) {
        std::fs::write(occupied.join(name), bytes).expect("写得进");
    }
    let before = in_trash(&mut client, json!({})).await;

    let reply = restore(&mut client, &session).await;
    assert_eq!(reason(&reply), Some("session_exists"), "{reply}");
    assert_eq!(reply["error"]["data"]["session"], child.as_str(), "{reply}");
    assert!(!in_place(&home, &session));
    for one in [&session, &child] {
        assert!(trashed(&home, one).join("deleted_at").exists());
    }
    assert_eq!(in_trash(&mut client, json!({})).await, before);

    for (id, method) in [("n1", "trash.restore"), ("n2", "trash.purge")] {
        let missing = json!({"session": "01900000-0000-7000-8000-000000000042"});
        let reply = client.call(id, method, missing).await;
        assert_eq!(
            reason(&reply),
            Some("session_not_found"),
            "{method}：{reply}"
        );
        for params in [json!({"session": "../昨天"}), json!({})] {
            let reply = client.call(id, method, params).await;
            assert_eq!(reason(&reply), Some("bad_params"), "{method}：{reply}");
        }
    }
}

/// 删的时候子代理还在跑：恢复以后不接着跑。父会话头一次载入时叫起它，它照崩了的收尾、向父会话补报 `aborted`，谁都不再请求模型。
#[tokio::test]
async fn a_child_cut_short_by_the_deletion_reports_once_its_parent_is_open_again() {
    let home = Home::new();
    let router = Router(Arc::new(vec![
        (
            "派一个去查",
            Script::new([
                Play::calls(&[("subagent", &agent("查 A"))]),
                Play::Says("派出去了。"),
            ]),
        ),
        ("查 A", Script::new([Play::Holds])),
    ]));
    let core = home.core_with_models(Arc::new(router.clone()), base_tools());
    let mut client = Client::connect(core);
    client.hello().await;
    let parent = client.create("c1", &home.work.to_string_lossy()).await;
    client.say("c2", &parent, "派一个去查").await;
    home.until_turns(&parent, 1).await;
    let child = started_child(&home.log(&parent)).expect("派出去了");
    until("子代理停在请求上", || {
        !router.0[1].1.requests().is_empty()
    })
    .await;
    removed(&mut client, &parent).await;
    let reply = restore(&mut client, &parent).await;
    assert_eq!(
        reply["result"],
        json!({"sessions": [parent, child.as_str()]}),
        "{reply}"
    );
    assert!(!reported_jobs(&home.log(&parent)), "恢复不载入，谁都没动");

    client.subscribe("w", &parent).await;
    until("子代理补报给父会话", || {
        reported_jobs(&home.log(&parent))
    })
    .await;
    let reasons: Vec<ChildReason> = home
        .log(&parent)
        .iter()
        .filter_map(|event| match &event.body {
            Body::ChildReported(report) => Some(report.reason.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(reasons, [ChildReason::Aborted]);
    let asked = [0, 1].map(|n| router.0[n].1.requests().len());
    assert_eq!(asked, [2, 1], "主会话、子代理都没有再请求");
}

/// 组里第二个挪的（组长自己）挪不动：目录不可写，换上一层要改它里面的 `..`。子会话已经回去了，回 `internal_error`；组长还在
/// 回收处、列得出来；挪得动了再恢复一次，接着挪完。照权限挡，只在 Unix 上；别的系统上的走法由 `miyu-store` 的
/// `trash/tests/by_hand.rs` 守。
#[cfg(unix)]
#[tokio::test]
async fn a_restore_that_stops_halfway_goes_on_the_next_time() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    let script = Script::new(["主线。", "支线。"].map(Play::Says));
    let mut client = Client::connect(home.core(&script));
    client.hello().await;
    let session = spoken(&home, &mut client, "c1", "挪到一半的").await;
    let child = branch(&home, &mut client, &session, "支线的第一句").await;
    removed(&mut client, &session).await;
    let chmod = |mode| {
        let dir = trashed(&home, &session);
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).expect("改得了");
    };
    chmod(0o500);
    let reply = restore(&mut client, &session).await;
    chmod(0o700);
    assert_eq!(reason(&reply), Some("internal_error"), "{reply}");
    assert_eq!(
        listed(&mut client, "l1").await,
        std::slice::from_ref(&child)
    );
    let left = in_trash(&mut client, json!({})).await;
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0]["session"], session.as_str());
    assert_eq!(left[0]["children"], 0);

    let reply = restore(&mut client, &session).await;
    assert_eq!(reply["result"], json!({"sessions": [session]}), "{reply}");
    assert_eq!(in_trash(&mut client, json!({})).await, [] as [Value; 0]);
    let mut back = listed(&mut client, "l2").await;
    back.sort();
    let mut both = [session, child];
    both.sort();
    assert_eq!(back, both);
}
