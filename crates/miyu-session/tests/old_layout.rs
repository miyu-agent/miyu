//! 旧摆法的会话（施工 SF-1）：施工以前造的快照里核心的几行拼在 system 里、没有 `layout`、没有 `host`、`permission_rule`。
//! 把一个新会话的 `session.created` 指到这样一份老快照上再载入：system 照快照里的发，一块 `host`、`permission_rule` 都不注入；
//! 第二轮的请求是第一轮的前缀延伸，指纹比出来没有不同。新会话那一边：system 里没有核心的几行，两块事实各一块，第二轮不再带。

use miyu_kernel::event::Body;
use miyu_kernel::request::Request;
use miyu_policy::Snapshot;
use miyu_session::testkit::{Play, Script};
use miyu_store::blob::Blobs;

use crate::support::jobs::base_system;
use crate::support::*;

/// 施工 SF-1 以前造的会话 system 里核心的几行（权限、本机文件的路径、本机、版本，一行一句）。
const OLD_LINES: &str = "A <permission> block gives the permission level from that point on. In read_only, neither \
file tools nor commands can write anything. In full, there are no limits. Only the user can change the level.\n\
Relative paths in links and embeds in a reply resolve against the session working directory.\n\
The local machine runs Arch Linux.\nYou run in miyu-agent 0.9.0.";

/// 日志里内核注入的事实，照先后：类别。
fn kinds(home: &Home, session: &miyu_kernel::id::SessionId) -> Vec<String> {
    home.log(session)
        .into_iter()
        .filter_map(|event| match event.body {
            Body::ContextInjected(fact) => Some(fact.kind.as_str().to_string()),
            _ => None,
        })
        .collect()
}

/// 每次主请求记下的第一处不同。
fn differences(home: &Home, session: &miyu_kernel::id::SessionId) -> Vec<String> {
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

/// 后一次请求是前一次的前缀延伸：工具面、system 一样，前一次的消息原样在前面。
fn extends(before: &Request, after: &Request) {
    assert_eq!(after.system, before.system);
    assert_eq!(
        serde_json::to_string(&after.tools).expect("写得成"),
        serde_json::to_string(&before.tools).expect("写得成")
    );
    assert_eq!(after.messages[..before.messages.len()], before.messages[..]);
}

#[tokio::test]
async fn an_old_layout_session_keeps_its_system_and_gets_no_new_facts() {
    let home = Home::new();
    let tools = base_system();
    let handle = home
        .create_full(
            &Script::new([]),
            &tools,
            Opening::default(),
            Lines::default(),
        )
        .await;
    let session = handle.id().clone();
    stop(&handle).await;

    // 拿新会话的快照改成施工以前的样子：没有 `layout`、两块事实的原文，核心的几行拼在 system 里。
    let blobs = Blobs::new(home.root.blobs());
    let log = home.log(&session);
    let Body::SessionCreated(created) = &log[0].body else {
        panic!("第 1 条应该是造会话：{:?}", log[0]);
    };
    let mut old = Snapshot::from_bytes(&blobs.get(&created.policy).unwrap()).unwrap();
    assert_eq!(old.layout, miyu_policy::LAYOUT, "新会话是新摆法");
    assert!(old.core.facts.host.is_some() && old.core.facts.permission_rule.is_some());
    old.layout = 0;
    old.core.facts.host = None;
    old.core.facts.permission_rule = None;
    let persona = old.system.split("\n\n").next().unwrap().to_string();
    let rest = old.system[persona.len()..].to_string();
    old.system = format!("{persona}\n\n{OLD_LINES}{rest}");
    let bytes = old.to_bytes();
    let text = String::from_utf8(bytes.clone()).unwrap();
    for absent in ["\"layout\"", "\"host\"", "\"permission_rule\""] {
        assert!(!text.contains(absent), "老快照没有 {absent}");
    }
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
    let mut pushes = watch(&handle).await;
    ask(&handle, "m1", say("在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    ask(&handle, "m2", say("还在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    let requests: Vec<Request> = script.requests().into_iter().map(|(_, r)| r).collect();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].system, old.system, "system 照老快照发");
    extends(&requests[0], &requests[1]);
    let injected = kinds(&home, &session);
    assert!(
        !injected
            .iter()
            .any(|kind| kind == "host" || kind == "permission_rule"),
        "老快照不注入新的两块：{injected:?}"
    );
    assert_eq!(differences(&home, &session)[1], "None", "第二轮没有不同");
}

#[tokio::test]
async fn a_new_session_carries_the_core_lines_once_as_facts() {
    let home = Home::new();
    let tools = base_system();
    let script = Script::new([Play::Says("好。"), Play::Says("嗯。")]);
    let handle = home
        .create_full(&script, &tools, Opening::default(), Lines::default())
        .await;
    let session = handle.id().clone();
    let mut pushes = watch(&handle).await;
    ask(&handle, "m1", say("在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    ask(&handle, "m2", say("还在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    let requests: Vec<Request> = script.requests().into_iter().map(|(_, r)| r).collect();
    let rule = include_str!("../../../resources/core/permission-rule.txt");
    assert!(
        !requests[0].system.contains(rule.trim_end()),
        "{}",
        requests[0].system
    );
    assert!(!requests[0].system.contains("You run in miyu-agent"));
    let injected = kinds(&home, &session);
    let count = |name: &str| injected.iter().filter(|kind| *kind == name).count();
    assert_eq!(
        (count("host"), count("permission_rule")),
        (1, 1),
        "{injected:?}"
    );
    let first = |name: &str| injected.iter().position(|kind| kind == name).unwrap();
    assert!(first("host") < first("env") && first("env") < first("permission_rule"));
    assert!(first("permission_rule") < first("permission"));
    extends(&requests[0], &requests[1]);
    assert_eq!(differences(&home, &session)[1], "None", "第二轮没有不同");
}

/// 量尺（施工 SF-1）：出厂工具面、软件工程师人格的新会话第一次请求，system 和第一条 user 的字块写进 `MIYU_SF1_OUT`（JSON），
/// 拿 o200k 数。
#[tokio::test]
#[ignore = "量尺：MIYU_SF1_OUT=/路径 跑"]
async fn measure_the_first_request() {
    let Ok(out) = std::env::var("MIYU_SF1_OUT") else {
        return;
    };
    let home = Home::new();
    let script = Script::new([Play::Says("好。")]);
    let handle = home
        .create_full(
            &script,
            &base_system(),
            Opening::default(),
            Lines::default(),
        )
        .await;
    let mut pushes = watch(&handle).await;
    ask(&handle, "m1", say("在吗")).await.expect("会话在跑");
    until_turn_ends(&mut pushes).await;
    let request = script.requests()[0].1.clone();
    let miyu_kernel::request::Message::User { blocks } = &request.messages[0] else {
        panic!("第一条是 user");
    };
    let texts: Vec<String> = blocks
        .iter()
        .filter_map(|block| match block {
            miyu_kernel::block::Block::Text(text) => Some(text.text.clone()),
            _ => None,
        })
        .collect();
    let dump = serde_json::json!({"system": request.system, "user": texts});
    std::fs::write(out, dump.to_string()).expect("写得出");
}
