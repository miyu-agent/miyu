//! 手写的另配的头里引用密钥、环境变量（施工 PH-1，`internal/blueprint/models.md` 的 `headers`）：配置里只写
//! `{secret:…}`、`{env:…}`，发请求时照 `key` 的取法换成真值；取不到的这一家当场 `no_model`，原话带供应商、头名、占位，
//! 不带值。施工 PH-3 起请求级字段照这一次真发的模型换，资料里没有的换成空的。

use std::time::Duration;

use crate::support::calling::{asking, blobs, entry, frozen};
use crate::support::routing::{hellos, routes};
use miyu_config::secret::Reference;
use miyu_http::testkit::Server;
use miyu_session::Unanswered;
use serde_json::json;

/// 一家 `relay` 在 `base_url`，key 和两个头都是引用。
fn source(base_url: &str) -> String {
    format!(
        "[providers.relay]\ndriver = \"openai-chat\"\nbase_url = \"{base_url}\"\nkey = {{ env = \"RELAY_KEY\" }}\nheaders = [\"x-relay-token: Bearer {{secret:relay-token}}\", \"x-trace: t_{{env:TRACE_ID}}\"]\n\n[models]\nchat = \"relay/m1\"\n"
    )
}

#[tokio::test]
async fn header_references_are_filled_when_sending() {
    let server = Server::start(hellos(1)).await;
    let config = frozen(
        &source(&server.base_url),
        &[
            (Reference::Env("RELAY_KEY".to_string()), "sk-relay"),
            (Reference::Secret("relay-token".to_string()), "tok-live-1"),
            (Reference::Env("TRACE_ID".to_string()), "abc"),
        ],
    );
    let routes = routes(json!({"providers": {}}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    entry(&routes)
        .call(&config, &blobs, asking(None, "title", "hi"))
        .await
        .expect("答得上来");
    let received = server.received();
    assert_eq!(
        received[0].header("x-relay-token"),
        Some("Bearer tok-live-1")
    );
    assert_eq!(received[0].header("x-trace"), Some("t_abc"));
    assert_eq!(received[0].header("authorization"), Some("Bearer sk-relay"));
}

#[tokio::test]
async fn a_missing_reference_is_no_model_without_the_value() {
    let server = Server::start(hellos(1)).await;
    let config = frozen(
        &source(&server.base_url),
        &[
            (Reference::Env("RELAY_KEY".to_string()), "sk-relay"),
            (Reference::Env("TRACE_ID".to_string()), "abc"),
        ],
    );
    let routes = routes(json!({"providers": {}}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    let answered = entry(&routes)
        .call(&config, &blobs, asking(None, "title", "hi"))
        .await;
    assert_eq!(
        answered,
        Err(Unanswered::NoModel(
            r#"provider "relay" header "x-relay-token" has no usable {secret:relay-token}"#
                .to_string()
        ))
    );
    assert!(server.received().is_empty(), "没发");
}

/// 施工 PH-3：`{model}`、`{context_window}`、`{max_output}` 照这一次真发的模型换；这个模型资料里没有的那几格换成空的。
#[tokio::test]
async fn request_fields_are_filled_when_sending() {
    let server = Server::start(hellos(1)).await;
    let source = format!(
        "[providers.relay]\ndriver = \"openai-chat\"\nbase_url = \"{0}\"\nheaders = [\"x-model: model={{model}}\", \"x-window: window={{context_window}}\", \"x-max: max={{max_output}}\"]\n\n[models]\nchat = \"relay/m1\"\n",
        server.base_url
    );
    let config = frozen(&source, &[]);
    let routes = routes(json!({"providers": {}}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    entry(&routes)
        .call(&config, &blobs, asking(None, "title", "hi"))
        .await
        .expect("答得上来");
    let received = server.received();
    assert_eq!(received[0].header("x-model"), Some("model=m1"));
    assert_eq!(received[0].header("x-window"), Some("window="));
    assert_eq!(received[0].header("x-max"), Some("max="));
}
