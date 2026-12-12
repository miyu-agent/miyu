//! 新会话的 system 只留人格（施工 SF-2）：子代理的场所说明、「关于你」不进 system，是第一条 user 里最前的两块事实，排在
//! `host` 前面、任务前面，第二轮不再带、请求是前缀延伸。`layout` 1 的会话（SF-1 起、SF-2 以前造的）载入以后照旧：system 里拼着
//! 它们，不注入新的两块，第二轮没有不同。

use miyu_kernel::event::Body;
use miyu_kernel::id::SessionId;
use miyu_kernel::request::Request;
use miyu_policy::Snapshot;
use miyu_session::testkit::{Play, Script};
use miyu_store::blob::Blobs;

use crate::support::jobs::base_system;
use crate::support::*;

const VENUE: &str = include_str!("../../../resources/core/jobs/subagent-venue.txt");

/// 「关于你」那一块（称呼「小林」）。
const BLOCK: &str = "<user>\nname: 小林\n</user>";

/// 父会话第 1 层的子会话，带「关于你」。
fn child() -> Lines {
    Lines {
        lineage: Some(miyu_session::Lineage {
            parent: SessionId::parse("01a0f233-cfec-7023-8ed5-2a037a1d5ec8").expect("合写法"),
            depth: 1,
            workspace_from: None,
        }),
        profile: miyu_policy::Profile {
            name: "小林".to_string(),
            ..miyu_policy::Profile::default()
        },
        ..Lines::default()
    }
}

fn kinds(home: &Home, session: &SessionId) -> Vec<String> {
    home.log(session)
        .into_iter()
        .filter_map(|event| match event.body {
            Body::ContextInjected(fact) => Some(fact.kind.as_str().to_string()),
            _ => None,
        })
        .collect()
}

fn differences(home: &Home, session: &SessionId) -> Vec<String> {
    home.log(session)
        .into_iter()
        .filter_map(|event| match event.body {
            Body::ModelCalled(called) => Some(called),
            _ => None,
        })
        .filter(|called| !called.aside())
        .map(|called| format!("{:?}", called.first_difference))
        .collect()
}

fn first_user(request: &Request) -> Vec<String> {
    let miyu_kernel::request::Message::User { blocks } = &request.messages[0] else {
        panic!("第一条是 user");
    };
    blocks
        .iter()
        .filter_map(|block| match block {
            miyu_kernel::block::Block::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect()
}

/// 两轮：`在吗`、`还在吗`，交回两次请求。
async fn two_turns(handle: &miyu_session::Handle, script: &Script) -> Vec<Request> {
    let mut pushes = watch(handle).await;
    ask(handle, "m1", say("在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    ask(handle, "m2", say("还在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    script.requests().into_iter().map(|(_, r)| r).collect()
}

#[tokio::test]
async fn a_new_child_carries_the_venue_and_the_profile_once_as_facts() {
    let home = Home::new();
    let script = Script::new([Play::Says("好。"), Play::Says("嗯。")]);
    let handle = home
        .create_full(&script, &base_system(), Opening::default(), child())
        .await;
    let session = handle.id().clone();
    let requests = two_turns(&handle, &script).await;
    assert_eq!(requests[0].system, "You are a helpful software engineer.");
    let texts = first_user(&requests[0]);
    assert_eq!(texts[0], VENUE, "场所说明最前：{texts:?}");
    assert_eq!(texts[1], format!("{BLOCK}\n"), "接着是「关于你」");
    assert!(
        texts.last().is_some_and(|text| text.contains("在吗")),
        "任务最后：{texts:?}"
    );
    let injected = kinds(&home, &session);
    let count = |name: &str| injected.iter().filter(|kind| *kind == name).count();
    assert_eq!((count("venue"), count("profile")), (1, 1), "{injected:?}");
    let first = |name: &str| injected.iter().position(|kind| kind == name).unwrap();
    assert!(first("venue") < first("profile") && first("profile") < first("host"));
    assert_eq!(requests[1].system, requests[0].system);
    assert_eq!(
        requests[1].messages[..requests[0].messages.len()],
        requests[0].messages[..]
    );
    assert_eq!(differences(&home, &session)[1], "None", "第二轮没有不同");
}

#[tokio::test]
async fn a_layout_one_session_keeps_its_system_and_gets_no_new_facts() {
    let home = Home::new();
    let tools = base_system();
    let handle = home
        .create_full(&Script::new([]), &tools, Opening::default(), child())
        .await;
    let session = handle.id().clone();
    stop(&handle).await;

    // 拿新会话的快照改成 1 的样子：场所说明、「关于你」拼在人设后面，没有 `core.facts.venue`、MCP 的关闭那一句。
    let blobs = Blobs::new(home.root.blobs());
    let log = home.log(&session);
    let Body::SessionCreated(created) = &log[0].body else {
        panic!("第 1 条应该是造会话：{:?}", log[0]);
    };
    let mut old = Snapshot::from_bytes(&blobs.get(&created.policy).unwrap()).unwrap();
    assert_eq!(old.layout, miyu_policy::LAYOUT);
    old.layout = 1;
    old.core.facts.venue = None;
    if let Some(off) = old.core.facts.off.as_mut() {
        off.mcp.clear();
    }
    old.system = format!("{}\n\n{}\n\n{BLOCK}", old.system, VENUE.trim_end());
    let bytes = old.to_bytes();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(!text.contains("\"venue\":\"") && !text.contains("\"mcp\":\""));
    let old_hash = blobs.put(&bytes).unwrap();
    let dir = home.root.session_dir(&session);
    let (segment, content) = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter_map(|path| Some((path.clone(), std::fs::read_to_string(&path).ok()?)))
        .find(|(_, content)| content.contains(&created.policy.to_string()))
        .expect("找得到造会话那一段");
    std::fs::write(
        &segment,
        content.replacen(&created.policy.to_string(), &old_hash.to_string(), 1),
    )
    .unwrap();

    let script = Script::new([Play::Says("好。"), Play::Says("嗯。")]);
    let handle = home.load_with(&session, &script, &tools).await;
    let requests = two_turns(&handle, &script).await;
    assert_eq!(requests[0].system, old.system, "system 照 1 的快照发");
    let injected = kinds(&home, &session);
    assert!(
        !injected
            .iter()
            .any(|kind| kind == "venue" || kind == "profile" || kind == "mcp"),
        "1 的快照不注入新的几块：{injected:?}"
    );
    assert_eq!(differences(&home, &session)[1], "None", "第二轮没有不同");
}

/// 照「无功能」写的预设（`unlisted = "off"`，同 `resources/presets/none.toml`；`fixed` 只有出厂的能写）、装着「注入环境信息」
/// 那几个功能的 `lines`。
fn nothing_on(lines: Lines) -> Lines {
    let text = "[preset]\nunlisted = \"off\"\n";
    let features = miyu_policy::features::Features::new(
        miyu_policy::shown::ALL
            .iter()
            .map(|id| miyu_policy::features::Feature {
                id: (*id).to_string(),
                package: miyu_policy::shown::PACKAGE.to_string(),
                tools: Vec::new(),
                service: None,
                script: None,
            })
            .collect(),
    );
    let file = miyu_policy::preset::read(text).expect("合写法");
    Lines {
        preset: Some(miyu_policy::preset::Chosen::new(
            "none".to_string(),
            file,
            &features,
        )),
        features: Some(features),
        ..lines
    }
}

/// 「无功能」下带场所说明的子会话、群会话（施工 SF-2）：场所说明跟着「场所说明」（`env-venue`）关着，内核一块事实都不注入，
/// system 只有人设。
#[tokio::test]
async fn nothing_on_a_child_or_a_group_adds_no_facts() {
    let group = Lines {
        venue: miyu_kernel::id::VenueId::parse("qq:group:1").unwrap(),
        group: true,
        ..Lines::default()
    };
    for lines in [nothing_on(child()), nothing_on(group)] {
        let home = Home::new();
        let script = Script::new([Play::Says("好。")]);
        let handle = home
            .create_full(
                &script,
                &miyu_tool::Catalog::default(),
                Opening::default(),
                lines,
            )
            .await;
        let session = handle.id().clone();
        let mut pushes = watch(&handle).await;
        ask(&handle, "m1", say("在吗")).await.expect("会话在跑");
        until_turn_ends(&mut pushes).await;
        let request = script.requests()[0].1.clone();
        assert_eq!(request.system, "You are a helpful software engineer.");
        assert_eq!(kinds(&home, &session), Vec::<String>::new());
        assert_eq!(first_user(&request).len(), 1, "{request:?}");
    }
}

/// 量尺（施工 SF-2）：出厂工具面、软件工程师人格的几种新会话（本机、本机带「关于你」、子代理、群会话）第一次请求的 system 和
/// 第一条 user 的字块写进 `MIYU_SF2_OUT`（JSON），拿 o200k 数。
#[tokio::test]
#[ignore = "量尺：MIYU_SF2_OUT=/路径 跑"]
async fn measure_the_first_requests() {
    let Ok(out) = std::env::var("MIYU_SF2_OUT") else {
        return;
    };
    let group = Lines {
        venue: miyu_kernel::id::VenueId::parse("qq:group:1").unwrap(),
        group: true,
        ..Lines::default()
    };
    let profiled = Lines {
        profile: child().profile,
        ..Lines::default()
    };
    let plain_child = Lines {
        profile: miyu_policy::Profile::default(),
        ..child()
    };
    let mut dump = serde_json::Map::new();
    for (name, lines) in [
        ("local", Lines::default()),
        ("profile", profiled),
        ("child", plain_child),
        ("group", group),
    ] {
        let home = Home::new();
        let script = Script::new([Play::Says("好。")]);
        let handle = home
            .create_full(&script, &base_system(), Opening::default(), lines)
            .await;
        let mut pushes = watch(&handle).await;
        ask(&handle, "m1", say("在吗")).await.expect("会话在跑");
        until_turn_ends(&mut pushes).await;
        let request = script.requests()[0].1.clone();
        dump.insert(
            name.to_string(),
            serde_json::json!({"system": request.system, "user": first_user(&request)}),
        );
    }
    std::fs::write(out, serde_json::Value::Object(dump).to_string()).expect("写得出");
}
