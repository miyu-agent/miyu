//! 知识库的两件工具接在会话上（施工 K-1 下，`internal/blueprint/knowledge.md`「怎么走」第六条）：真知识库的目录、真会话，执行器
//! 替身照剧本调工具，数据根在临时目录。查得到至少一个库才有两件，建了第一个库下一个回合有、删光了下一个回合没有；群会话里
//! 也有，预设关着的没有；人格收窄的只查得到列着的，收窄成空的没有。

use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{Body, Event};
use miyu_kernel::id::VenueId;
use miyu_kernel::request::Request;
use miyu_kernel::session::Command;
use miyu_session::Handle;
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::*;

/// 基础系统、记忆加知识库的两件，照包登记，和核心里一样（预设照包开关）。
fn catalog(home: &Home) -> Catalog {
    let resources = home.resources.path();
    Catalog::in_packages(vec![
        (
            miyu_tool::BASESYSTEM,
            miyu_basesystem::tools(resources).expect("读得出"),
        ),
        (
            miyu_memory::PACKAGE,
            miyu_memory::tools(resources).expect("读得出"),
        ),
        (
            miyu_knowledge::PACKAGE,
            miyu_knowledge::tools(resources).expect("读得出"),
        ),
    ])
    .expect("合写法")
}

async fn session(home: &Home, script: &Script, lines: Lines) -> Handle {
    home.create_full(script, &catalog(home), Opening::default(), lines)
        .await
}

/// 说 `words`，等到结束了 `turns` 轮，交回日志。
async fn chat(home: &Home, handle: &Handle, turns: usize, words: &str) -> Vec<Event> {
    let said = Command::Send {
        blocks: vec![Block::Text(Text::new(words.to_string()))],
        urgent: false,
        venue: None,
    };
    within(
        "回应",
        handle.command(id(&format!("cmd-{turns}")), alice(), said),
    )
    .await
    .expect("会话在跑");
    until_logged(home, handle.id(), |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            >= turns
    })
    .await
}

/// 日志里最后一次调用的结果。
fn last_result(log: &[Event]) -> String {
    let result = log
        .iter()
        .rev()
        .find_map(|event| match &event.body {
            Body::ToolResult(result) => Some(result),
            _ => None,
        })
        .expect("有一次调用");
    match result.blocks.as_slice() {
        [Block::Text(Text { text, .. })] => text.clone(),
        other => panic!("一段字：{other:?}"),
    }
}

/// 请求里有没有知识库的两件：两件一起有、一起没有。
fn shelved(request: &Request) -> bool {
    let names: Vec<&str> = request
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    let (search, read) = (names.contains(&"kb_search"), names.contains(&"kb_read"));
    assert_eq!(search, read, "两件一起给：{names:?}");
    search
}

fn call(name: &str, args: serde_json::Value) -> Play {
    Play::calls(&[(name, &args.to_string())])
}

/// 在 alice 的知识库 `kb` 里放一个文档。
fn put(home: &Home, kb: &str, path: &str, text: &str) {
    let file = home.root.knowledge().join(kb).join(path);
    std::fs::create_dir_all(file.parent().expect("有上一级")).expect("建得了");
    std::fs::write(file, text).expect("写得进");
}

/// 样本人格 `engineer` 收窄成 `bases`（写进数据根那一份 `persona.toml`）。
fn narrow(home: &Home, bases: &str) {
    let file = home.root.path().join("root/personas/engineer/persona.toml");
    std::fs::write(file, format!("[knowledge]\nbases = {bases}\n")).expect("写得进");
}

/// 预设 `quiet` 关了知识库这个功能（`[features]`），放进数据根；会话照装着的功能认工具归哪个功能：功能 `knowledge` 在包
/// `base-knowledge` 里（施工 PN-3 起两个编号不同，和核心里一样）。
fn knowledge_off(home: &Home) -> Lines {
    let text = "[features]\nknowledge = false\n";
    let dir = home.root.presets();
    std::fs::create_dir_all(&dir).expect("建得了");
    std::fs::write(dir.join("quiet.toml"), text).expect("写得进");
    let features = miyu_policy::features::Features::new(vec![miyu_policy::features::Feature {
        id: miyu_policy::preset::KNOWLEDGE.to_string(),
        package: miyu_knowledge::PACKAGE.to_string(),
        tools: Vec::new(),
        service: None,
        script: None,
    }]);
    let off = miyu_policy::preset::read(text).expect("合写法");
    Lines {
        preset: Some(miyu_policy::preset::Chosen::new(
            "quiet".to_string(),
            off,
            &features,
        )),
        features: Some(features),
        ..Lines::default()
    }
}

#[tokio::test]
async fn the_two_come_with_the_first_base_and_go_with_the_last() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。"), Play::Says("嗯。"), Play::Says("哦。")]);
    let handle = session(&home, &script, Lines::default()).await;
    chat(&home, &handle, 1, "在吗").await;
    put(&home, "notes", "cat.md", "# 猫\n\n团子是橘猫。\n");
    chat(&home, &handle, 2, "建了一个库").await;
    std::fs::remove_dir_all(home.root.knowledge()).expect("删得了");
    chat(&home, &handle, 3, "删光了").await;
    let requests = script.requests();
    assert!(!shelved(&requests[0].1), "一个库都没有的不给");
    assert!(shelved(&requests[1].1), "建了第一个库，下一个回合有了");
    assert!(!shelved(&requests[2].1), "删光了，下一个回合没了");
}

/// 库的目录这一刻读不了（施工 YC-2，压测里打开文件数用光的时候）：工具面、system 照快照里的不动，不当一个库都没有。原来两件
/// 工具跟着没了、缓存全断，读得了又换回来再断一次。只在 Unix 上（照权限挡读）。
#[cfg(unix)]
#[tokio::test]
async fn bases_that_cannot_be_read_right_now_leave_the_face_as_it_was() {
    use std::os::unix::fs::PermissionsExt;

    let home = Home::new();
    put(&home, "notes", "cat.md", "# 猫\n\n团子是橘猫。\n");
    let script = Script::new([Play::Says("好。"), Play::Says("嗯。")]);
    let handle = session(&home, &script, Lines::default()).await;
    chat(&home, &handle, 1, "在吗").await;
    let dir = home.root.knowledge();
    let mode = |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode));
    mode(0o000).expect("改得了权限");
    let log = chat(&home, &handle, 2, "还在吗").await;
    mode(0o700).expect("改得回来");
    let requests = script.requests();
    assert!(shelved(&requests[0].1), "有库的给");
    assert!(shelved(&requests[1].1), "读不了的照快照里的，两件还在");
    assert_eq!(
        requests[0].1.tools, requests[1].1.tools,
        "工具面一个字节不变"
    );
    assert_eq!(
        requests[0].1.system, requests[1].1.system,
        "system 一个字节不变"
    );
    assert_eq!(swaps(&log), 0, "没换快照");
}

#[tokio::test]
async fn she_finds_and_reads_only_what_her_persona_lists() {
    let home = Home::new();
    put(&home, "notes", "cat.md", "# 猫\n\n团子是橘猫。\n");
    put(&home, "secret", "plan.md", "团子的秘密计划\n");
    narrow(&home, r#"["notes", "gone"]"#);
    let script = Script::new([
        call("kb_search", serde_json::json!({"query": "团子"})),
        Play::Says("好。"),
        call(
            "kb_search",
            serde_json::json!({"query": "团子", "kb": "secret"}),
        ),
        Play::Says("好。"),
        call(
            "kb_read",
            serde_json::json!({"kb": "notes", "path": "cat.md"}),
        ),
        Play::Says("好。"),
        call(
            "kb_read",
            serde_json::json!({"kb": "secret", "path": "plan.md"}),
        ),
        Play::Says("好。"),
        call(
            "kb_read",
            serde_json::json!({"kb": "notes", "path": "nope.md"}),
        ),
        Play::Says("好。"),
        Play::Says("嗯。"),
    ]);
    let handle = session(&home, &script, Lines::default()).await;
    assert_eq!(
        last_result(&chat(&home, &handle, 1, "团子").await),
        "[notes] cat.md: 猫\n团子是橘猫。",
        "只搜人格列着的、在的那几个"
    );
    assert_eq!(
        last_result(&chat(&home, &handle, 2, "秘密").await),
        "There is no knowledge base secret.",
        "人格没列的当没有"
    );
    assert_eq!(
        last_result(&chat(&home, &handle, 3, "读").await),
        "# 猫\n\n团子是橘猫。\n"
    );
    assert_eq!(
        last_result(&chat(&home, &handle, 4, "读秘密").await),
        "There is no knowledge base secret."
    );
    assert_eq!(
        last_result(&chat(&home, &handle, 5, "读没有的").await),
        "There is no document nope.md in notes."
    );
    narrow(&home, "[]");
    chat(&home, &handle, 6, "收窄成空的").await;
    let requests = script.requests();
    assert!(shelved(&requests[0].1));
    assert!(
        !shelved(&requests.last().expect("有请求").1),
        "收窄成空的，下一个回合没了"
    );
}

#[tokio::test]
async fn groups_have_them_too_and_a_preset_can_turn_them_off() {
    let home = Home::new();
    put(&home, "notes", "cat.md", "团子是橘猫。\n");
    for (lines, has) in [
        (
            Lines {
                venue: VenueId::parse("qq:group:123456").expect("合写法"),
                group: true,
                ..Lines::default()
            },
            true,
        ),
        (knowledge_off(&home), false),
    ] {
        let script = Script::new([Play::Says("好。")]);
        let handle = session(&home, &script, lines).await;
        chat(&home, &handle, 1, "看看").await;
        assert_eq!(shelved(&script.requests()[0].1), has);
    }
}

/// 日志里换了几次策略快照。
fn swaps(log: &[Event]) -> usize {
    log.iter()
        .filter(
            |event| matches!(&event.body, Body::PolicyChanged(changed) if changed.policy.is_some()),
        )
        .count()
}

/// 在 alice 的知识库 `kb` 里写 `kb.toml`。
fn about(home: &Home, kb: &str, toml: &str) {
    let dir = home.root.knowledge().join(kb);
    std::fs::create_dir_all(&dir).expect("建得了");
    std::fs::write(dir.join("kb.toml"), toml).expect("写得进");
}

#[tokio::test]
async fn her_system_lists_the_bases_she_can_search() {
    // 施工 K-1 补：system 第 4 块，核心的几行后面；名字、说明照 kb.toml，没写的照编号。
    let home = Home::new();
    put(&home, "notes", "a.md", "て形\n");
    about(
        &home,
        "notes",
        "name = \"日语笔记\"\ndescription = \"学日语的笔记 <语法>\"\n",
    );
    put(&home, "plain", "a.txt", "字\n");
    put(&home, "world", "a.md", "镇子\n");
    about(&home, "world", "name = \"世界观\"\n");
    let script = Script::new([Play::Says("好。"), Play::Says("嗯。")]);
    let handle = session(&home, &script, Lines::default()).await;
    let log = chat(&home, &handle, 1, "在吗").await;
    assert_eq!(swaps(&log), 0, "造会话时就列了，第一个回合不换快照");
    about(&home, "world", "name = \"新世界\"\n");
    let log = chat(&home, &handle, 2, "改了名字").await;
    assert_eq!(swaps(&log), 1, "改了名字换一次");
    let requests = script.requests();
    // 施工 SF-1 起目录是第一轮开头的事实 `knowledge`，不在 system 里。
    assert!(!requests[0].1.system.contains("Knowledge bases"));
    assert!(
        said(&requests[0].1).contains(
            "Knowledge bases you can search:\n- notes: 日语笔记 — 学日语的笔记 \\u003c语法\\u003e\n- plain\n- world: 世界观\n"
        ),
        "照编号排，名字、说明转义：{}",
        said(&requests[0].1)
    );
    assert_eq!(requests[1].1.system, requests[0].1.system, "system 不动");
    assert!(
        said(&requests[1].1).ends_with("- world: 新世界\n改了名字"),
        "改了名字，下一个回合追加新的完整目录：{}",
        said(&requests[1].1)
    );
}

#[tokio::test]
async fn no_bases_or_a_preset_off_means_no_list_and_narrowing_lists_only_hers() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。")]);
    let bare = session(&home, &script, Lines::default()).await;
    chat(&home, &bare, 1, "在吗").await;
    assert!(
        !said(&script.requests()[0].1).contains("Knowledge bases"),
        "一个库都没有的不列"
    );

    put(&home, "notes", "a.md", "字\n");
    put(&home, "secret", "a.md", "字\n");
    let script = Script::new([Play::Says("好。")]);
    let quiet = session(&home, &script, knowledge_off(&home)).await;
    chat(&home, &quiet, 1, "在吗").await;
    assert!(
        !said(&script.requests()[0].1).contains("Knowledge bases"),
        "预设关着的不列"
    );

    narrow(&home, r#"["secret"]"#);
    let script = Script::new([Play::Says("好。")]);
    let narrowed = session(&home, &script, Lines::default()).await;
    chat(&home, &narrowed, 1, "在吗").await;
    assert!(
        said(&script.requests()[0].1).contains("Knowledge bases you can search:\n- secret\n"),
        "只列人格列着的：{}",
        said(&script.requests()[0].1)
    );
}

#[tokio::test]
async fn at_most_twenty_are_listed() {
    let home = Home::new();
    for n in 0..21 {
        put(&home, &format!("kb{n:02}"), "a.md", "字\n");
    }
    let script = Script::new([Play::Says("好。")]);
    let handle = session(&home, &script, Lines::default()).await;
    chat(&home, &handle, 1, "在吗").await;
    let system = &said(&script.requests()[0].1);
    assert!(system.contains("- kb19\n"), "{system}");
    assert!(!system.contains("- kb20"), "第 21 个不列：{system}");
    assert!(system.contains("- and 1 more\n"), "{system}");
}

#[tokio::test]
async fn the_list_sits_before_the_preset_line_and_needs_the_two_tools() {
    let home = Home::new();
    put(&home, "notes", "a.md", "字\n");
    // 预设关了记忆：system 末尾是那一行，列出来的那一块在它前面（26 第四节第 4、5 块）。
    let features = miyu_policy::features::Features::new(
        [
            (miyu_policy::preset::MEMORY, "base-memory"),
            (miyu_policy::preset::KNOWLEDGE, miyu_knowledge::PACKAGE),
        ]
        .into_iter()
        .map(|(id, package)| miyu_policy::features::Feature {
            id: id.to_string(),
            package: package.to_string(),
            tools: Vec::new(),
            service: None,
            script: None,
        })
        .collect(),
    );
    let file = miyu_policy::preset::read("[features]\nmemory = false\n").expect("合写法");
    let script = Script::new([Play::Says("好。")]);
    let lines = Lines {
        preset: Some(miyu_policy::preset::Chosen::new(
            "quiet".to_string(),
            file,
            &features,
        )),
        ..Lines::default()
    };
    let handle = session(&home, &script, lines).await;
    chat(&home, &handle, 1, "在吗").await;
    let system = &said(&script.requests()[0].1);
    assert!(
        system.contains("Knowledge bases you can search:\n- notes\n"),
        "{system}"
    );

    // 没装知识库这个包的（目录里没有那两件）：库在也不列。
    let script = Script::new([Play::Says("好。"), Play::Says("嗯。")]);
    let resources = home.resources.path();
    let without = Catalog::in_packages(vec![(
        miyu_tool::BASESYSTEM,
        miyu_basesystem::tools(resources).expect("读得出"),
    )])
    .expect("合写法");
    let handle = home
        .create_full(&script, &without, Opening::default(), Lines::default())
        .await;
    chat(&home, &handle, 1, "在吗").await;
    chat(&home, &handle, 2, "还在吗").await;
    for (_, request) in script.requests() {
        assert!(
            !said(&request).contains("Knowledge bases"),
            "{}",
            said(&request)
        );
    }
}

/// 请求里人这一边的字，照先后接起来（施工 SF-1 起知识库目录是第一轮开头的事实）。
pub(crate) fn said(request: &miyu_kernel::request::Request) -> String {
    request
        .messages
        .iter()
        .filter_map(|message| match message {
            miyu_kernel::request::Message::User { blocks } => Some(blocks),
            _ => None,
        })
        .flatten()
        .filter_map(|block| match block {
            miyu_kernel::block::Block::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect()
}
