//! 她搜的时候也不等补（施工 KB-1，`internal/blueprint/knowledge.md`「她的工具」）：库里要补的多（迁移刚拷进几千篇），
//! `kb_search` 照现有的索引搜、末尾说一句索引还在建，补的活排后台；这一轮不卡在补索引上。

use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{Body, Event};
use miyu_kernel::session::Command;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::*;

fn catalog(home: &Home) -> Catalog {
    let resources = home.resources.path();
    Catalog::in_packages(vec![(
        miyu_knowledge::PACKAGE,
        miyu_knowledge::tools(resources).expect("读得出"),
    )])
    .expect("合写法")
}

/// 说一句，等这一轮结束，交回每次调用的结果。
async fn results(home: &Home, script: &Script) -> Vec<String> {
    let handle = home
        .create_full(script, &catalog(home), Opening::default(), Lines::default())
        .await;
    let said = Command::Send {
        blocks: vec![Block::Text(Text::new("查一下团子".to_string()))],
        urgent: false,
        venue: None,
    };
    within("回应", handle.command(id("cmd-1"), alice(), said))
        .await
        .expect("会话在跑");
    let log: Vec<Event> = until_logged(home, handle.id(), |log| {
        log.iter()
            .any(|event| matches!(event.body, Body::TurnEnded(_)))
    })
    .await;
    log.iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => match result.blocks.as_slice() {
                [Block::Text(Text { text, .. })] => Some(text.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn her_search_on_a_base_still_being_built_says_so_instead_of_waiting() {
    let home = Home::new();
    let notes = home.root.knowledge().join("notes");
    std::fs::create_dir_all(&notes).expect("建得了");
    for n in 0..300 {
        std::fs::write(
            notes.join(format!("d{n}.md")),
            format!("# 笔记 {n}\n\n团子是一只橘猫。\n"),
        )
        .expect("写得进");
    }
    let script = Script::new([
        Play::calls(&[("kb_search", r#"{"query": "团子"}"#)]),
        Play::Says("好。"),
    ]);
    let results = results(&home, &script).await;
    assert_eq!(
        results,
        ["Nothing found.\n\nThe index is still being built, so results may be incomplete."],
        "照补之前的索引搜（空的），说一句还在建"
    );
}
