//! 另配的头里照这一次请求填的几格（施工 PH-3，`internal/blueprint/models.md` 的 `headers`）：`{model}`、`{context_window}`、
//! `{max_output}` 在真发模型请求的那一刻照真发的模型名、这个模型的窗口、这一次的输出上限填，哪一格没有值的整条不发；
//! 试一家、查额度这些不是模型请求的路上，用到它们的头整条不发，别的头照旧。

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::support::calling::{asking, blobs, entry, frozen};
use crate::support::routing::{hellos, resolved, routes};
use miyu_config::secret::{Reference, Secret};
use miyu_http::testkit::{Reply, Server};
use miyu_http::{Proxy, fetcher};
use miyu_models::matching::Vendors;
use miyu_models::profile::Profiles;
use miyu_session::{ModelData, Observed, Probe, Probed, quota};

/// 四个头：模型、窗口、最大输出各一个，加一个只用环境变量的。
const HEADERS: &str = r#"headers = ["x-model: {model}", "x-ctx: {context_window}", "x-out: {max_output}", "x-trace: t_{env:TRACE_ID}"]"#;

/// 一家 `relay` 在 `base_url`，头是 [`HEADERS`]，`models.chat` 指着 `relay/m1`；模型手写的资料另写 `model` 那几行。
fn source(base_url: &str, model: &str) -> String {
    format!(
        "[providers.relay]\ndriver = \"openai-chat\"\nbase_url = \"{base_url}\"\n{HEADERS}\n\n[providers.relay.models.m1]\n{model}\n[models]\nchat = \"relay/m1\"\n"
    )
}

fn trace() -> Vec<(Reference, &'static str)> {
    vec![(Reference::Env("TRACE_ID".to_string()), "abc")]
}

fn secret(reference: &Reference) -> Option<Secret> {
    (*reference == Reference::Env("TRACE_ID".to_string()))
        .then(|| Secret::new("abc").expect("合写法"))
}

/// 一次性调用照 `source` 问一句，最多输出 `max_tokens`，交回假服务器收到的那一个请求的四个头。
async fn sent_headers(model: &str, max_tokens: Option<u32>) -> [Option<String>; 4] {
    let server = Server::start(hellos(1)).await;
    let config = frozen(&source(&server.base_url, model), &trace());
    let routes = routes(json!({"providers": {}}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    let mut ask = asking(None, "title", "hi");
    ask.max_tokens = max_tokens;
    entry(&routes)
        .call(&config, &blobs, ask)
        .await
        .expect("答得上来");
    let received = server.received();
    assert_eq!(received.len(), 1);
    ["x-model", "x-ctx", "x-out", "x-trace"]
        .map(|name| received[0].header(name).map(str::to_string))
}

fn some(values: [&str; 4]) -> [Option<String>; 4] {
    values.map(|value| Some(value.to_string()))
}

#[tokio::test]
async fn a_model_request_fills_the_model_window_and_max_output() {
    assert_eq!(
        sent_headers("window = 64000\nmax_output = 8000\n", Some(500)).await,
        some(["m1", "64000", "500", "t_abc"]),
        "最大输出照这一次写进请求的"
    );
    assert_eq!(
        sent_headers("window = 64000\nmax_output = 8000\n", None).await,
        some(["m1", "64000", "8000", "t_abc"]),
        "请求没写输出上限的照模型资料"
    );
}

#[tokio::test]
async fn a_header_without_a_value_is_not_sent() {
    let [model, ctx, out, trace] = sent_headers("", None).await;
    assert_eq!(model.as_deref(), Some("m1"));
    assert_eq!(
        (ctx, out),
        (None, None),
        "窗口、最大输出都不知道：这两条不发"
    );
    assert_eq!(trace.as_deref(), Some("t_abc"), "别的头照发");
}

/// 试一家：列模型拿到 404，照写的模型发一句。发的那一句不是会话的模型请求，用到请求那几格的头不发。
#[tokio::test]
async fn a_provider_test_drops_the_request_headers() {
    let server = Server::start(
        [
            vec![Reply::error(404, &[], r#"{"error":"no list"}"#)],
            hellos(1),
        ]
        .concat(),
    )
    .await;
    let text = source(&server.base_url, "window = 64000\nmax_output = 8000\n");
    let resolved = resolved(&text);
    let values = resolved.values();
    let data = ModelData::new(Profiles::default(), Vendors::default(), None)
        .with_fetcher(fetcher(Proxy::Off).expect("造得出客户端"));
    data.loaded(None, Observed::default());
    let probed = miyu_session::probe(
        &Arc::new(data),
        Probe {
            values: &values,
            resolved: &resolved,
            secret: &secret,
            id: "relay",
            model: Some("m1"),
            text: "hi",
            save: false,
        },
    )
    .await;
    assert!(matches!(probed, Probed::Worked { .. }), "{probed:?}");
    let received = server.received();
    assert_eq!(received.len(), 2, "列一次、发一句");
    let asked = &received[1];
    assert_eq!(asked.method, "POST");
    for name in ["x-model", "x-ctx", "x-out"] {
        assert_eq!(asked.header(name), None, "{name}");
    }
    assert_eq!(asked.header("x-trace"), Some("t_abc"));
}

/// 查额度：不是模型请求，用到请求那几格的头不发，别的照旧。
#[tokio::test]
async fn a_quota_request_drops_the_request_headers() {
    let usage = r#"{"usage":{"rolling":{"status":"ok","percent":4,"resetsAt":"2026-11-14T08:31:28.000Z"}}}"#;
    let server = Server::start(vec![Reply::error(
        200,
        &[("Content-Type", "application/json")],
        usage,
    )])
    .await;
    let profiles = Profiles::parse(&json!({"providers": {"opencode-go": {
        "quota": {"url": format!("{}/usage", server.base_url), "format": "opencode-go"}
    }}}))
    .expect("档案写法对");
    let data = ModelData::new(profiles, Vendors::default(), None)
        .with_fetcher(fetcher(Proxy::Off).expect("造得出客户端"));
    data.loaded(None, Observed::default());
    let text = format!(
        "[providers.opencode-go]\ndriver = \"openai-chat\"\nbase_url = \"http://127.0.0.1:9/v1\"\nkey = {{ env = \"TRACE_ID\" }}\n{HEADERS}\n\n[models]\nchat = \"opencode-go/m\"\n"
    );
    let values = resolved(&text).values();
    assert!(
        quota(&data, &values, &secret, "opencode-go")
            .await
            .is_some(),
        "查得到"
    );
    let received = server.received();
    assert_eq!(received.len(), 1);
    for name in ["x-model", "x-ctx", "x-out"] {
        assert_eq!(received[0].header(name), None, "{name}");
    }
    assert_eq!(received[0].header("x-trace"), Some("t_abc"));
}
