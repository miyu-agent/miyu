//! `model.call` 的 `effort`（施工 MC-2，`internal/blueprint/models.md`「协议」`model.call`）：不写、`null` 只照配置；写法不对的
//! `bad_params`、不发；`none`、`disabled` 规整成 `off`；真发的模型这时没有这一档的照配置，不报错。
//!
//! `a/m` 手写 `off`、`low`、`high` 三档，配置的默认是 `high`；档案是空的，`off` 发 `"reasoning_effort":"none"`。

use serde_json::{Value, json};

use crate::support::providers::{data, profiles, routed, said};
use crate::support::*;
use miyu_http::testkit::Server;

/// 一家 `a` 在假服务器上；`models.chat` 是 `a/m`。
fn config(server: &Server) -> String {
    format!(
        "[providers.a]\ndriver = \"openai-chat\"\nbase_url = \"{}\"\n\n[providers.a.models.m]\nreasoning = [\"off\", \"low\", \"high\"]\neffort = \"high\"\n\n[models]\nchat = \"a/m\"\n",
        server.base_url
    )
}

/// 照 `config` 写好系统配置，连上请求模型是真路由的核心、握好手。
async fn connected(home: &Home, server: &Server) -> Client {
    home.write("etc/config.toml", &config(server));
    let mut client = Client::connect(routed(home, &[], data(profiles(json!({})))));
    client.hello().await;
    client
}

/// 问一句；`effort` 是 `None` 的不写这一格。
fn asked(effort: Option<Value>) -> Value {
    let mut params = json!({"purpose": "judge", "messages": [{"role": "user", "text": "hi"}]});
    if let Some(effort) = effort {
        params["effort"] = effort;
    }
    params
}

/// 假服务器收到的每一次请求的 `reasoning_effort`，照先后；没带的是 `Null`。
fn efforts(server: &Server) -> Vec<Value> {
    server
        .received()
        .iter()
        .map(|request| {
            let body: Value = serde_json::from_slice(&request.body).expect("JSON");
            body.get("reasoning_effort").cloned().unwrap_or(Value::Null)
        })
        .collect()
}

#[tokio::test]
async fn an_effort_of_the_wrong_shape_is_bad_params_and_nothing_is_sent() {
    let server = Server::start(Vec::new()).await;
    let home = Home::new();
    let mut client = connected(&home, &server).await;
    for (n, effort) in [
        json!(""),
        json!("x".repeat(33)),
        json!("档".repeat(33)),
        json!("hi\tgh"),
        json!(3),
        json!(true),
        json!(["off"]),
    ]
    .into_iter()
    .enumerate()
    {
        let params = asked(Some(effort));
        let reply = client
            .call(&format!("c{n}"), "model.call", params.clone())
            .await;
        assert_eq!(reason(&reply), Some("bad_params"), "{params} → {reply}");
    }
    assert!(server.received().is_empty(), "一个都没发");
}

#[tokio::test]
async fn the_effort_goes_out_when_the_model_has_it_and_the_config_decides_otherwise() {
    let cases = [
        (None, "high", "不写：照配置"),
        (Some(json!(null)), "high", "null：照配置"),
        (Some(json!("low")), "low", "有这一档：照它"),
        (Some(json!("off")), "none", "off：关掉思考"),
        (Some(json!("none")), "none", "none 规整成 off"),
        (Some(json!("disabled")), "none", "disabled 规整成 off"),
        (Some(json!("turbo")), "high", "没有这一档：照配置、不报错"),
        (Some(json!("档".repeat(32))), "high", "32 个字符收"),
    ];
    let server = Server::start(cases.iter().map(|_| said("ok")).collect()).await;
    let home = Home::new();
    let mut client = connected(&home, &server).await;
    for (n, (effort, _, why)) in cases.iter().enumerate() {
        let reply = client
            .call(&format!("c{n}"), "model.call", asked(effort.clone()))
            .await;
        assert_eq!(
            reply["result"],
            json!({"text": "ok", "provider": "a", "model": "m",
                "usage": {"uncached": 12, "cache_read": 0, "cache_write": 0, "output": 3}}),
            "{why}：回应的样子不变：{reply}"
        );
    }
    let expected: Vec<Value> = cases.iter().map(|(_, sent, _)| json!(sent)).collect();
    assert_eq!(efforts(&server), expected);
}
