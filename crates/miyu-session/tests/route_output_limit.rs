//! openai-chat 的输出上限照档案声明（施工 MO-1，`internal/blueprint/models.md`「驱动要守的约定」第 11 条）：开关写了
//! `fill_output_limit` 的，没写上限时照模型资料的最大输出带 `max_tokens`；一次性入口写了的照它，手写的资料压过目录；没开的、
//! 资料里没有最大输出的不带，和以前一个字节不差。
//!
//! 假服务器在本机回环上，一家 `deepseek` 指着它；目录是真目录裁出来的一份（`deepseek-flash` 的最大输出是 393216）。

use std::sync::Arc;
use std::time::Duration;

use crate::route_facts::trimmed;
use crate::support::calling::{asking, blobs, entry, frozen};
use crate::support::routing::{hellos, routes_with};
use miyu_http::testkit::Server;
use miyu_models::matching::Vendors;
use miyu_models::profile::Profiles;
use miyu_session::{ModelData, Observed, Routes};
use serde_json::json;

/// 档案里 `deepseek` 那一段是 `profile`；`catalog` 为真的读完了裁过的目录，不然没有目录。
fn routes(profile: serde_json::Value, catalog: bool) -> Routes {
    let profiles = json!({"providers": {"deepseek": profile}});
    let data = ModelData::new(
        Profiles::parse(&profiles).expect("档案写法对"),
        Vendors::default(),
        None,
    );
    data.loaded(catalog.then(trimmed), Observed::default());
    routes_with(Arc::new(data), Duration::from_secs(60))
}

/// 一家 `deepseek` 在 `base_url`，`models.chat` 是 `deepseek/deepseek-flash`；`model` 是这个模型手写的资料。
fn config(base_url: &str, model: &str) -> String {
    format!(
        "[providers.deepseek]\ndriver = \"openai-chat\"\nbase_url = \"{base_url}\"\n\n[providers.deepseek.models.\"deepseek-flash\"]\n{model}\n[models]\nchat = \"deepseek/deepseek-flash\"\n"
    )
}

/// 照 `routes`、手写的资料 `model` 发 `limits` 里的每一次（一次性入口写的上限），交回假服务器收到的请求体（原样的字节）。
async fn raw(routes: &Routes, model: &str, limits: &[Option<u32>]) -> Vec<Vec<u8>> {
    let server = Server::start(hellos(limits.len())).await;
    let config = frozen(&config(&server.base_url, model), &[]);
    let (_scratch, blobs) = blobs();
    let entry = entry(routes);
    for limit in limits {
        let mut ask = asking(None, "platform", "hi");
        ask.max_tokens = *limit;
        let _answered = entry.call(&config, &blobs, ask).await;
    }
    server.received().into_iter().map(|got| got.body).collect()
}

/// 同 [`raw`]，读成 JSON。
async fn sent(routes: &Routes, model: &str, limits: &[Option<u32>]) -> Vec<serde_json::Value> {
    raw(routes, model, limits)
        .await
        .iter()
        .map(|bytes| serde_json::from_slice(bytes).expect("请求体是 JSON"))
        .collect()
}

fn filling() -> serde_json::Value {
    json!({"compat": {"fill_output_limit": true}})
}

#[tokio::test]
async fn a_declared_profile_fills_the_limit_from_the_model_facts() {
    let sent = sent(&routes(filling(), true), "", &[None, Some(100)]).await;
    assert_eq!(sent[0]["max_tokens"], 393_216, "照目录的最大输出");
    assert_eq!(sent[1]["max_tokens"], 100, "一次性入口写了的照它");
}

#[tokio::test]
async fn a_written_max_output_beats_the_catalog() {
    let sent = sent(&routes(filling(), true), "max_output = 1000\n", &[None]).await;
    assert_eq!(sent[0]["max_tokens"], 1000, "手写的资料压过目录");
}

#[tokio::test]
async fn without_the_switch_the_request_is_unchanged() {
    let plain = raw(&routes(json!({}), true), "", &[None]).await;
    let off = raw(
        &routes(json!({"compat": {"fill_output_limit": false}}), true),
        "",
        &[None],
    )
    .await;
    let json: serde_json::Value = serde_json::from_slice(&plain[0]).expect("请求体是 JSON");
    assert!(json.get("max_tokens").is_none(), "没开的不带");
    assert_eq!(plain, off, "写成关的和没写的一个字节不差");
}

#[tokio::test]
async fn no_max_output_in_the_facts_means_no_limit() {
    let sent = sent(&routes(filling(), false), "", &[None]).await;
    assert!(
        sent[0].get("max_tokens").is_none(),
        "资料里没有最大输出的不带"
    );
}
