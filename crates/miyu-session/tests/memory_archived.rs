//! 导进来的只读存档（施工 SE-1 下补，设计 58 第二节第 8 条，`internal/blueprint/memory.md` 第六条）：存档载入了照样接回合库，不抽取。
//!
//! 一个会话聊了两轮、还没抽过，核心这时才交抽取要的几样（闲一眨眼就抽），载入以后再落一轮（协议上存档不收新的话，这里绕过
//! 端点直接交给会话，守的是记忆这一侧）：不是存档的闲下来照常抽（对照）；会话目录里放了存档标记的，闲多久都不发请求、没有抽到哪。
//! 转成能接着聊的（施工 ARC-1）：转以前的几轮一条都不进抽取的请求，转以后说的进；回合库照旧搜得到全部。

use std::time::Duration;

use miyu_http::testkit::Server;
use miyu_kernel::id::SessionId;
use miyu_session::testkit::{Play, Script};
use miyu_store::bundle::{MARKER, Marker, unarchive};

use crate::support::extracting::*;
use crate::support::meaning::{catalog, chat, persona};
use crate::support::*;

fn says(n: usize) -> Script {
    Script::new((0..n).map(|_| Play::Says("好。")))
}

/// 没交抽取的核心上聊两轮、停下，再交抽取（闲 100 毫秒就抽）：交回这个会话，一轮都还没抽。
async fn unextracted(home: &mut Home, server: &Server) -> SessionId {
    let handle = home
        .create_full(
            &says(2),
            &catalog(home),
            Opening::default(),
            Lines::default(),
        )
        .await;
    let session = handle.id().clone();
    chat(home, &handle, 1, "我养了一只猫").await;
    chat(home, &handle, 2, "它叫团子").await;
    stop(&handle).await;
    organizer(home, server, "");
    merged_just_now(home);
    assert_eq!(mark(home, &session), None, "还没抽过");
    session
}

/// 会话目录里放一份存档的标记，像导进来的那样。
fn archive(home: &Home, session: &SessionId) {
    let marker = Marker {
        archive: true,
        miyu: "test".to_string(),
        exported: "2026-11-04T00:00:00Z".to_string(),
        ..Marker::default()
    };
    std::fs::write(
        home.root.session_dir(session).join(MARKER),
        serde_json::to_vec(&marker).expect("写得成"),
    )
    .expect("写得进");
}

#[tokio::test]
async fn a_loaded_session_is_extracted_once_it_idles() {
    let server = Server::start(vec![every_turn("用户养了一只猫")]).await;
    let mut home = Home::new();
    let session = unextracted(&mut home, &server).await;
    let handle = home.load_with(&session, &says(1), &catalog(&home)).await;
    chat(&home, &handle, 3, "团子三岁了").await;
    requested(&server, 1).await;
    stop(&handle).await;
}

#[tokio::test]
async fn a_loaded_archive_is_never_extracted() {
    let server = Server::start(vec![every_turn("用户养了一只猫")]).await;
    let mut home = Home::new();
    let session = unextracted(&mut home, &server).await;
    archive(&home, &session);
    let handle = home.load_with(&session, &says(1), &catalog(&home)).await;
    chat(&home, &handle, 3, "团子三岁了").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(server.received().is_empty(), "存档不抽取");
    assert_eq!(mark(&home, &session), None);
    stop(&handle).await;
}

#[tokio::test]
async fn a_converted_archive_is_extracted_only_from_what_is_said_after_converting() {
    let server = Server::start(vec![every_turn("团子三岁了")]).await;
    let mut home = Home::new();
    let session = unextracted(&mut home, &server).await;
    archive(&home, &session);
    assert!(unarchive(&home.root.session_dir(&session)).expect("转得成"));

    // 载入了、一句都没说：闲下来也不拿旧对话去抽。
    let handle = home.load_with(&session, &says(2), &catalog(&home)).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(server.received().is_empty(), "旧对话不抽取");

    // 攒够两轮才抽（出厂的 `memory.extract_turns`）：旧的也算的话，说一句就抽了。
    chat(&home, &handle, 3, "团子三岁了").await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(server.received().is_empty(), "旧对话不算进要攒的几轮");
    chat(&home, &handle, 4, "它最爱吃鱼").await;
    requested(&server, 1).await;
    let body = String::from_utf8(server.received()[0].body.clone()).expect("请求体是 JSON");
    for new in ["团子三岁了", "它最爱吃鱼"] {
        assert!(asked(&server, 0).contains(new), "转以后说的进：{body}");
    }
    for old in ["我养了一只猫", "它叫团子"] {
        assert!(!body.contains(old), "转以前的不进：{body}");
    }
    for _ in 0..200 {
        if mark(&home, &session).is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    stop(&handle).await;
    // 假服务器每一轮都交一条候选，留得下的只有这一段里真有的那几轮。
    let turns = ended_turns(&home, &session);
    let kept = extracted(&home);
    assert!(!kept.is_empty());
    for entry in &kept {
        assert!(turns[2..].contains(&entry.sources[0].turn), "{kept:?}");
    }

    // 回合库照旧搜得到转以前的。
    home.memory.settle();
    let (index, _) = home.recall.turns(&persona());
    let found = index.search("一只猫", 10).expect("搜得了");
    assert!(
        found.iter().any(|hit| hit.key.contains(session.as_str())),
        "{found:?}"
    );
}
