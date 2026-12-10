//! 另配的请求头里引用的密钥、环境变量（施工 PH-1，`internal/blueprint/models.md` 的 `headers`）：和 `key` 一样进 `secret.list`
//! 的 `used_by`，取不到的报 `unknown_secret`、`env_not_set` 警告，设上以后不报；问题里不带头的原文。

use serde_json::{Value, json};

use miyu_session::testkit::Script;

use crate::support::*;

/// 一眼看得出是假的令牌。
const FAKE: &str = "tok-FAKE-HEADER-0001";

/// 一家 `relay`：一个头引用密钥、一个头引用环境变量。
const CONFIG: &str = "[providers.relay]\nbase_url = \"https://relay.invalid/v1\"\nheaders = [\"x-relay-token: Bearer {secret:relay-token}\", \"x-trace: t_{env:PH1_TRACE}\"]\n";

/// 连上带供应商那几项的核心，环境是 `env`，握过手。
async fn client(home: &Home, env: &[(&str, &str)]) -> Client {
    let core = home.core_with_items(
        &Script::new([]),
        None,
        env,
        miyu_models::settings::ProviderSettings::ITEMS,
    );
    let mut client = Client::connect(core);
    client.hello().await;
    client
}

/// 回应里引用取不到的那几条：原因码、键、级别。
fn missing(reply: &Value) -> Vec<(Value, Value, Value)> {
    reply["result"]["problems"]
        .as_array()
        .expect("有问题的列表")
        .iter()
        .filter(|problem| problem["code"] == "unknown_secret" || problem["code"] == "env_not_set")
        .map(|problem| {
            (
                problem["code"].clone(),
                problem["key"].clone(),
                problem["level"].clone(),
            )
        })
        .collect()
}

#[tokio::test]
async fn header_references_are_listed_and_warned_like_keys() {
    let home = Home::new();
    home.write("etc/config.toml", CONFIG);
    let mut client = client(&home, &[]).await;
    let got = client.call("get-1", "config.get", json!({})).await;
    assert_eq!(
        missing(&got),
        [
            (
                json!("unknown_secret"),
                json!("providers.relay.headers"),
                json!("warning")
            ),
            (
                json!("env_not_set"),
                json!("providers.relay.headers"),
                json!("warning")
            ),
        ]
    );
    let text = got["result"]["problems"].to_string();
    assert!(!text.contains("Bearer"), "问题里不带头的原文：{text}");
    let listed = client.call("list-1", "secret.list", json!({})).await;
    assert_eq!(
        listed["result"],
        json!({"secrets": [
            {"name": "relay-token", "set": false, "used_by": ["providers.relay.headers"]},
        ]})
    );
    let set = client
        .call(
            "set-1",
            "secret.set",
            json!({"name": "relay-token", "value": FAKE}),
        )
        .await;
    assert!(set.get("error").is_none(), "{set}");
    let got = client.call("get-2", "config.get", json!({})).await;
    assert_eq!(
        missing(&got),
        [(
            json!("env_not_set"),
            json!("providers.relay.headers"),
            json!("warning")
        )],
        "设上的不报"
    );
    assert!(!got.to_string().contains(FAKE));
}

#[tokio::test]
async fn header_references_in_the_core_environment_are_not_warned() {
    let home = Home::new();
    home.write("etc/config.toml", CONFIG);
    let mut client = client(&home, &[("PH1_TRACE", "abc")]).await;
    let got = client.call("get-1", "config.get", json!({})).await;
    assert_eq!(
        missing(&got),
        [(
            json!("unknown_secret"),
            json!("providers.relay.headers"),
            json!("warning")
        )]
    );
}
