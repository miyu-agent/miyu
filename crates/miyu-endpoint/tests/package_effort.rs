//! 选思考强度（施工 PC-5，设计 53 第四节）：真核心装一个带 `judge.model`、`judge.effort` 的包（前缀 `talk`）。`config.schema`
//! 那一项 `type` 是 `effort`、多一格 `model`（就是指的那一项自己的 `key`），不带档位、不带 `max`；值照写的存、读回、交给包，
//! 写法不对的拒，`unset` 删掉以后没有值（照模型自己的设置）。

use serde_json::{Value, json};

use miyu_endpoint::config::{Config, Environment};
use miyu_session::ConfigSource;

use crate::support::*;

const BOT: &str = r#"[package]
name = { en = "Bot" }
prefix = "talk"

[settings.judge]
name = { en = "Judge" }

[settings.judge.model]
type = "model"
name = { en = "Judge model" }

[settings.judge.effort]
type = "effort"
model = "judge.model"
name = { en = "Thinking effort" }
"#;

fn item<'a>(schema: &'a Value, key: &str) -> &'a Value {
    schema["items"]
        .as_array()
        .expect("有项")
        .iter()
        .find(|item| item["key"] == key)
        .unwrap_or_else(|| panic!("没有 {key}：{schema}"))
}

async fn connected(home: &Home) -> Client {
    home.write("opt/bot/package.toml", BOT);
    let mut client = Client::connect(packaged::core(home));
    client.hello().await;
    client
}

#[tokio::test]
async fn the_schema_names_the_model_setting_it_follows() {
    let home = Home::new();
    let mut client = connected(&home).await;
    let schema = client.call("s1", "config.schema", json!({})).await["result"].clone();
    let effort = item(&schema, "talk.judge.effort");
    assert_eq!(
        effort,
        &json!({
            "applies": "head_start",
            "common": false,
            "control": "text",
            "description": "",
            "group": "bot",
            "key": "talk.judge.effort",
            "layers": ["system"],
            "model": "talk.judge.model",
            "name": "Thinking effort",
            "package": "bot",
            "page": "packages",
            "section": "judge",
            "type": "effort"
        }),
        "只多 `model`，不带档位、不带 `max`"
    );
    let model = item(&schema, "talk.judge.model");
    assert_eq!(model["key"], effort["model"], "同一份回应里找得到它");
    assert_eq!(model["type"], "reference");
    assert!(model.get("model").is_none(), "别的项不带：{model}");
    let carrying = schema["items"]
        .as_array()
        .expect("有")
        .iter()
        .filter(|one| one.get("model").is_some())
        .count();
    assert_eq!(carrying, 1, "只有 effort 那一项带");
}

#[tokio::test]
async fn a_level_is_stored_as_written_refused_when_malformed_and_unset() {
    let home = Home::new();
    let mut client = connected(&home).await;
    let set = |id: &str, change: Value| {
        (
            id.to_string(),
            json!({"layer": "system", "changes": [change]}),
        )
    };
    let (id, params) = set("w1", json!({"key": "talk.judge.effort", "value": "xhigh"}));
    let reply = client.call(&id, "config.set", params).await;
    assert!(
        reply.get("error").is_none(),
        "不照模型的档位查，模型都没选也写得进：{reply}"
    );
    let got = client
        .call("g1", "config.get", json!({"keys": ["talk.judge.effort"]}))
        .await;
    assert_eq!(
        got["result"]["items"]["talk.judge.effort"]["value"], "xhigh",
        "{got}"
    );
    for (n, bad) in [json!(""), json!("a".repeat(33)), json!("hi\tgh"), json!(3)]
        .into_iter()
        .enumerate()
    {
        let (id, params) = set(
            &format!("b{n}"),
            json!({"key": "talk.judge.effort", "value": bad}),
        );
        let reply = client.call(&id, "config.set", params).await;
        assert!(reply.get("error").is_some(), "{bad} 不收：{reply}");
    }
    let (id, params) = set("u1", json!({"key": "talk.judge.effort", "unset": true}));
    let reply = client.call(&id, "config.set", params).await;
    assert!(reply.get("error").is_none(), "{reply}");
    let got = client
        .call("g2", "config.get", json!({"keys": ["talk.judge.effort"]}))
        .await;
    assert!(
        got["result"]["items"]["talk.judge.effort"]
            .get("value")
            .is_none_or(Value::is_null),
        "删掉了就没有值：{got}"
    );
    assert!(
        !std::fs::read_to_string(home.root.path().join("etc/config.toml"))
            .unwrap_or_default()
            .contains("effort"),
        "配置文件里也没了"
    );
}

#[test]
fn a_level_is_handed_over_as_written() {
    let home = Home::new();
    home.write("opt/bot/package.toml", BOT);
    home.write(
        "etc/config.toml",
        "[talk.judge]\nmodel = \"a/m\"\neffort = \"Max\"\n",
    );
    let resources = miyu_store::resources::ResourceRoot::at(default_resources());
    let mut found = miyu_endpoint::packages::load(&resources, &home.root, Vec::new());
    let items = miyu_endpoint::packages::settle(&mut found, &[]);
    let config = Config::load(&home.root, None, items, Environment::of(&[]));
    assert_eq!(
        config.package_settings("bot").map(Value::Object),
        Some(json!({"judge.model": "a/m", "judge.effort": "Max"})),
        "照原样交，不规整大小写"
    );
}
