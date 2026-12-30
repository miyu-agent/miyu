//! 会话中途技能列表变了（施工 X-11 下，`internal/blueprint/skills.md`「定了的」第 2 条）：回合开始照这一刻再找一遍，和她最后看到的
//! 不一样的，在这一轮的尾巴上交一份新的完整列表（`<skills-changed>`），system 不改；交过的下一轮不再交；新放的文件夹当场
//! 放开只读；一个都没有了的说一句；什么都没变的不交。

use std::sync::Arc;

use miyu_kernel::block::Block;
use miyu_kernel::request::{Message, Request};
use miyu_kernel::tool::Access;
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_tool::testkit::{Act, Fake};
use miyu_tool::{Catalog, Tool};

use crate::support::*;

/// 在数据根里放技能 `name`；交回 `SKILL.md` 的路径（列出来的写法：Windows 上反斜杠换成 `/`）。
fn put(home: &Home, name: &str) -> String {
    let dir = home.root.skills().join(name);
    std::fs::create_dir_all(&dir).expect("建得了");
    let file = dir.join("SKILL.md");
    std::fs::write(
        &file,
        format!("---\nname: {name}\ndescription: Do {name}.\n---\n正文\n"),
    )
    .expect("写得进");
    let file = file.to_string_lossy().into_owned();
    if cfg!(windows) {
        file.replace('\\', "/")
    } else {
        file
    }
}

/// 请求里的全部字（不算 system），连成一段。
fn words(request: &Request) -> String {
    request
        .messages
        .iter()
        .flat_map(|message| match message {
            Message::User { blocks }
            | Message::Assistant { blocks }
            | Message::Tool { blocks, .. } => blocks.iter(),
        })
        .filter_map(|block| match block {
            Block::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect()
}

async fn turn(handle: &Handle, command: &str) {
    let mut pushes = watch(handle).await;
    ask(handle, command, say("hi")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
}

#[tokio::test]
async fn a_skill_added_mid_session_comes_in_the_tail_once_and_opens_its_folder() {
    let home = Home::new();
    put(&home, "notes");
    let read = Fake::new("read", Access::Read, Act::Echo);
    let catalog = Catalog::new([Arc::clone(&read) as Arc<dyn Tool>]).expect("合写法");
    let added = home
        .root
        .path()
        .join("root/skills/pdf/SKILL.md")
        .to_string_lossy()
        .into_owned();
    let script = Script::new([
        Play::Says("一。"),
        Play::calls(&[("read", &serde_json::json!({ "path": added }).to_string())]),
        Play::Says("二。"),
        Play::Says("三。"),
    ]);
    let handle = home.create_with(&script, &catalog).await;
    turn(&handle, "cmd-1").await;
    put(&home, "pdf");
    turn(&handle, "cmd-2").await;
    turn(&handle, "cmd-3").await;
    let requests = script.requests();
    assert!(
        !words(&requests[0].1).contains("<skills-changed>"),
        "没变的不交"
    );
    let second = words(&requests[1].1);
    assert_eq!(second.matches("<skills-changed>").count(), 1, "{second}");
    assert!(second.contains("- notes: Do notes."), "完整列表：{second}");
    assert!(second.contains("- pdf: Do pdf."), "{second}");
    assert_eq!(read.calls().len(), 1, "新放的当场放开只读");
    assert_eq!(requests[1].1.system, requests[0].1.system, "system 不改");
    let last = words(&requests.last().expect("有").1);
    assert_eq!(
        last.matches("<skills-changed>").count(),
        1,
        "交过的不再交：{last}"
    );
    // 施工 SF-1 起一套来源：第一轮开头内核交完整目录，变了的那一轮换快照、内核再交一份；回合尾巴（模块 `skills`）一块都不交。
    let skills: Vec<(bool, String)> = home
        .log(handle.id())
        .into_iter()
        .filter_map(|event| match event.body {
            miyu_kernel::event::Body::ContextInjected(fact) if fact.kind.as_str() == "skills" => {
                Some((event.by == miyu_kernel::origin::By::Kernel, fact.text))
            }
            _ => None,
        })
        .collect();
    assert_eq!(skills.len(), 2, "{skills:?}");
    assert!(skills.iter().all(|(kernel, _)| *kernel), "{skills:?}");
    assert!(!skills[0].1.contains("<skills-changed>"), "头一回不包外壳");
    assert!(
        !requests[0].1.system.contains("Skills you can use"),
        "不在 system 里"
    );
}

#[tokio::test]
async fn when_every_skill_is_gone_the_tail_says_so() {
    let home = Home::new();
    put(&home, "notes");
    let read = Fake::new("read", Access::Read, Act::Echo);
    let catalog = Catalog::new([Arc::clone(&read) as Arc<dyn Tool>]).expect("合写法");
    let script = Script::new([Play::Says("一。"), Play::Says("二。")]);
    let handle = home.create_with(&script, &catalog).await;
    turn(&handle, "cmd-1").await;
    std::fs::remove_dir_all(home.root.skills()).expect("删得了");
    turn(&handle, "cmd-2").await;
    let second = words(&script.requests()[1].1);
    assert!(
        second.contains("<skills-changed>\nNo skills are available now.\n</skills-changed>\n"),
        "{second}"
    );
}

/// 条数不变也要换检索表。只改了技能目录时，预览和下一轮的声明也要对得上。
#[tokio::test]
async fn skill_search_tracks_replacements_and_returns_to_inline() {
    let home = Home::new();
    let preset = "[preset]\nname = \"Library\"\nlazy_skills = true\n";
    std::fs::create_dir_all(home.root.presets()).unwrap();
    std::fs::write(home.root.presets().join("library.toml"), preset).unwrap();
    let features = miyu_policy::features::Features::default();
    let lines = Lines {
        preset: Some(miyu_policy::preset::Chosen::new(
            "library".into(),
            miyu_policy::preset::read(preset).unwrap(),
            &features,
        )),
        features: Some(features),
        ..Lines::default()
    };
    let catalog =
        Catalog::new([Fake::new("read", Access::Read, Act::Echo) as Arc<dyn Tool>]).unwrap();
    for i in 0..40 {
        put(&home, &format!("sample-{i}"));
    }
    let script = Script::new([
        Play::Says("一。"),
        Play::calls(&[("skill_search", r#"{"query":"new-guide"}"#)]),
        Play::Says("二。"),
        Play::Says("三。"),
    ]);
    let handle = home
        .create_full(&script, &catalog, Opening::default(), lines)
        .await;
    turn(&handle, "cmd-1").await;
    assert_eq!(handle.tools().await.unwrap(), ["read", "skill_search"]);
    assert!(!words(&script.requests()[0].1).contains("sample-"));
    std::fs::remove_dir_all(home.root.skills().join("sample-2")).unwrap();
    put(&home, "new-guide");
    turn(&handle, "cmd-2").await;
    assert!(words(&script.requests()[2].1).contains("new-guide"));
    let path = home.root.presets().join("library.toml");
    std::fs::write(&path, preset.replace("true", "false")).unwrap();
    assert_eq!(handle.tools().await.unwrap(), ["read"]);
    std::fs::write(&path, preset).unwrap();
    assert_eq!(handle.tools().await.unwrap(), ["read", "skill_search"]);
    std::fs::remove_dir_all(home.root.skills()).unwrap();
    put(&home, "last-guide");
    assert_eq!(handle.tools().await.unwrap(), ["read"]);
    turn(&handle, "cmd-3").await;
    let requests = script.requests();
    assert!(words(&requests[3].1).contains("- last-guide:"));
    assert_eq!(requests[3].1.tools.len(), 1);
}
