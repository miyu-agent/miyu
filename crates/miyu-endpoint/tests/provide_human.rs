//! 扩展的工具结果带给人看的那一句（施工 PK-H1，`docs/zh/reference/extensions.md` 的 `tool.call`）：指自己包的字、字段对得上的
//! 记进结果的 `human`（出错的也记），视图照连接的语言换成字，`human.get` 的 `said` 里有包的那一句；借别的包的、字里没有的、
//! 字段对不上的丢掉这一格、结果照常。那一句不进模型的请求。

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use miyu_kernel::event::{Body, Said};
use miyu_session::testkit::{Play, Script};
use miyu_tool::Catalog;

use crate::support::extensions::*;
use crate::support::*;

const TOOLS: [&str; 5] = [
    "told",
    "told_error",
    "told_other",
    "told_unknown",
    "told_fields",
];

fn tools() -> Value {
    let spec = |name: &str| {
        json!({"name": name, "description": "A test tool.", "input_schema": {"type": "object"},
               "access": "read", "venues": ["local"]})
    };
    json!({"tools": TOOLS.map(spec)})
}

/// 等到 `path` 里记下的有 `n` 行。
async fn lines(path: &std::path::Path, n: usize) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while read(path).lines().count() < n {
        assert!(tokio::time::Instant::now() < deadline, "等不到 {n} 行");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn an_extension_tool_tells_people_in_its_own_words() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "bridge");
    install_providing(
        &home,
        "bridge",
        &program.name(),
        "always",
        &steps(&[&step, "hello", &format!("ask:provide:{}", tools()), "serve"]),
    );
    home.write(
        "opt/bridge/human/en.json",
        r#"{"said": {"sent": "Sent to {to}"}}"#,
    );
    home.write(
        "opt/bridge/human/zh.json",
        r#"{"said": {"sent": "发给了 {to}"}}"#,
    );
    let calls: Vec<(&str, &str)> = TOOLS.iter().map(|name| (*name, "{}")).collect();
    let script =
        Script::new([Play::calls(&calls), Play::Says("好。")]).titles([Play::Says("测试")]);
    let core = Arc::new(
        home.core_full(&script, Catalog::default(), None, TOKEN)
            .with_extension_timing(quick()),
    );
    core.start_extensions();
    lines(&path, 3).await;
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    let session = client.create("c1", "~").await;

    client.say("s1", &session, "发一下").await;
    home.until_turns(&session, 1).await;

    // 五件只读的并行跑，结果照到达的先后记：照给模型的那段字认是哪一件。
    let mut told: Vec<(String, Option<Said>)> = home
        .log(&session)
        .iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => {
                Some((format!("{:?}", result.blocks), result.human.clone()))
            }
            _ => None,
        })
        .collect();
    told.sort_by(|a, b| a.0.cmp(&b.0));
    let told: Vec<Option<Said>> = told.into_iter().map(|(_, human)| human).collect();
    assert_eq!(
        told,
        [
            Some(Said::new("software/bridge/sent").with("to", "Alice")),
            Some(Said::new("software/bridge/sent").with("to", "Bob")),
            None,
            None,
            None,
        ],
        "照字排：told、told_error 收（出错的也收），told_fields、told_other、told_unknown 丢"
    );

    // 不进模型的请求：第二次请求里有五个结果，没有那一句的编号、也没有换出来的字。
    let requests = format!("{:?}", script.requests());
    assert!(requests.contains("told_error done"), "第二次请求带着结果");
    for absent in ["software/bridge", "Alice", "Sent to", "发给了"] {
        assert!(!requests.contains(absent), "请求里不该有 {absent}");
    }

    // 视图照连接的语言（中文）换成字。
    let page = client
        .call("p", "view.page", json!({"session": session, "view": true}))
        .await;
    let mut said: Vec<(String, Value)> = page["result"]["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("{page}"))
        .iter()
        .filter(|entry| entry["kind"] == "tool")
        .map(|entry| {
            (
                entry["name"].as_str().unwrap_or_default().to_string(),
                entry["title"]["said"].clone(),
            )
        })
        .collect();
    said.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        said,
        [
            ("told".to_string(), json!("发给了 Alice")),
            ("told_error".to_string(), json!("发给了 Bob")),
            ("told_fields".to_string(), Value::Null),
            ("told_other".to_string(), Value::Null),
            ("told_unknown".to_string(), Value::Null),
        ],
        "{page}"
    );

    // 头自己换字的照 `human.get` 的 `said`：包的那一句在里面，照要的语言。
    for (language, phrase) in [("en", "Sent to {to}"), ("zh", "发给了 {to}")] {
        let got = client
            .call("h", "human.get", json!({"language": language}))
            .await;
        assert_eq!(
            got["result"]["said"]["software/bridge/sent"], phrase,
            "{language}"
        );
    }
    core.stop_extensions().await;
}
