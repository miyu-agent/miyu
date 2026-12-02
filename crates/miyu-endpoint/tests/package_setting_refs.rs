//! 引用依赖包的设置（施工 PK-11，`internal/blueprint/packages.md`「配置项」第 6 条、`config.md`「协议」）：真核心走一遍。
//! 助手包写 `[settings.voice] from = "say.voice"`，`config.schema` 在助手那一组里多一行 `say.voice`（`package`、`group` 是助手，
//! 带 `declared_by`），两边改的、读的都是同一个键；指错了的装不上（`package_invalid`，`bad_setting_ref` 那一句）；依赖不在了、
//! 新版里没了那一项的，那一行不画、不报错。

use serde_json::{Value, json};

use crate::support::ported::served;
use crate::support::*;

/// 被引用的包：前缀 `say`，一项音色、一组引擎下的模型。
const SAY: &str = r#"[package]
protocol = [1, 1]
name = { en = "Say", zh = "朗读" }
prefix = "say"

[settings.voice]
type = "text"
name = { en = "Default voice", zh = "默认音色" }
description = { en = "The engine's voice id.", zh = "引擎的音色编号。" }

[settings.minimax]
name = { en = "MiniMax" }

[settings.minimax.model]
type = "text"
name = { en = "Model" }

[ui]
"#;

/// 新版的朗读：没有音色了。
const SAY_WITHOUT_VOICE: &str = r#"[package]
protocol = [1, 1]
name = { en = "Say", zh = "朗读" }
prefix = "say"

[settings.speed]
type = "int"
name = { en = "Speed" }

[ui]
"#;

/// 依赖朗读的助手：自己一项唤醒词，后面引用朗读的音色；一组「声音」里引用引擎的模型。
fn assistant(voice: &str) -> String {
    format!(
        r#"[package]
protocol = [1, 1]
name = {{ en = "Assistant", zh = "助手" }}

[depends]
packages = ["say"]

[settings.wake]
type = "text"
name = {{ en = "Wake word" }}

[settings.voice]
{voice}

[settings.after]
type = "bool"
name = {{ en = "After" }}

[settings.sound]
name = {{ en = "Sound", zh = "声音" }}

[settings.sound.model]
from = "say.minimax.model"

[ui]
"#
    )
}

fn good() -> String {
    assistant("from = \"say.voice\"\ntype = \"text\"")
}

/// `config.schema` 里键是 `key` 的每一行。
fn rows<'a>(schema: &'a Value, key: &str) -> Vec<&'a Value> {
    schema["items"]
        .as_array()
        .expect("有")
        .iter()
        .filter(|one| one["key"] == key)
        .collect()
}

/// 这几行里画在组 `group` 的那一行。
fn in_group<'a>(rows: &[&'a Value], group: &str) -> &'a Value {
    rows.iter()
        .find(|one| one["group"] == group)
        .unwrap_or_else(|| panic!("{group} 那一组没有：{rows:?}"))
}

/// `config.schema` 里每一行的键，照先后。
fn keys(schema: &Value) -> Vec<&str> {
    schema["items"]
        .as_array()
        .expect("有")
        .iter()
        .filter_map(|one| one["key"].as_str())
        .collect()
}

async fn whole(client: &mut Client, id: &str) -> Value {
    client.call(id, "config.schema", json!({})).await["result"].clone()
}

#[tokio::test]
async fn a_referenced_setting_is_drawn_in_both_groups_under_one_key() {
    let home = Home::new();
    home.write("opt/say/package.toml", SAY);
    home.write("opt/assistant/package.toml", &good());
    let mut client = Client::connect(packaged::core(&home));
    client.hello().await;
    let schema = whole(&mut client, "s1").await;

    let voice = rows(&schema, "say.voice");
    assert_eq!(voice.len(), 2, "朗读那一组一行、助手那一组一行：{schema}");
    let own = in_group(&voice, "say");
    let shared = in_group(&voice, "assistant");
    assert_eq!(own["package"], "say");
    assert!(own.get("declared_by").is_none(), "{own}");
    assert_eq!(
        (&shared["package"], &shared["declared_by"]),
        (&json!("assistant"), &json!("say")),
        "{shared}"
    );
    let mut same = shared.clone();
    same["package"] = own["package"].clone();
    same["group"] = own["group"].clone();
    same.as_object_mut().expect("是对象").remove("declared_by");
    assert_eq!(&same, own, "别的格和朗读那一行一样：名字、说明、类型、控件");

    let order = keys(&schema);
    let wake = order
        .iter()
        .position(|key| *key == "assistant.wake")
        .expect("有");
    assert_eq!(
        &order[wake..wake + 3],
        ["assistant.wake", "say.voice", "assistant.after"],
        "照清单写的先后，排在唤醒词后面"
    );
    assert!(
        !order.iter().any(|key| key.starts_with("assistant.voice")),
        "不新建键"
    );

    let model = rows(&schema, "say.minimax.model");
    assert_eq!(model.len(), 2, "{schema}");
    assert_eq!(in_group(&model, "say")["section"], "minimax");
    assert_eq!(
        in_group(&model, "assistant")["section"],
        "sound",
        "画在引用写在的那一组"
    );
    assert!(
        schema["groups"]
            .as_array()
            .expect("有")
            .iter()
            .any(|group| group["id"] == "assistant"
                && group["sections"] == json!([{"id": "sound", "name": "声音"}])),
        "{schema}"
    );

    let asked = client
        .call("s2", "config.schema", json!({"keys": ["say.voice"]}))
        .await;
    assert_eq!(
        rows(&asked["result"], "say.voice").len(),
        1,
        "写了 keys 的只问那一项本身：{asked}"
    );
}

#[tokio::test]
async fn both_places_read_and_write_the_same_key() {
    let home = Home::new();
    home.write("opt/say/package.toml", SAY);
    home.write("opt/assistant/package.toml", &good());
    let mut client = Client::connect(packaged::core(&home));
    client.hello().await;
    let schema = whole(&mut client, "s1").await;
    let shared = in_group(&rows(&schema, "say.voice"), "assistant").clone();
    let key = shared["key"].as_str().expect("有键");
    let set = client
        .call(
            "w1",
            "config.set",
            json!({"layer": "system", "changes": [{"key": key, "value": "female-shaonv"}]}),
        )
        .await;
    assert!(set.get("error").is_none(), "{set}");
    let got = client
        .call("g1", "config.get", json!({"keys": ["say.voice"]}))
        .await;
    assert_eq!(
        got["result"]["items"]["say.voice"]["value"], "female-shaonv",
        "助手那一行写的就是朗读的那一项：{got}"
    );
    let mine = client
        .call("g2", "config.get", json!({"keys": ["assistant.voice"]}))
        .await;
    assert_eq!(
        reason(&mine),
        Some("unknown_config_key"),
        "助手没有自己的一份：{mine}"
    );
}

#[tokio::test]
async fn a_reference_whose_target_is_gone_is_not_drawn() {
    for (case, say) in [
        ("依赖不在了", None),
        ("新版里没了那一项", Some(SAY_WITHOUT_VOICE.to_string())),
        (
            "类型变了",
            Some(SAY.replace(
                "[settings.voice]\ntype = \"text\"",
                "[settings.voice]\ntype = \"int\"",
            )),
        ),
    ] {
        let home = Home::new();
        if let Some(say) = &say {
            home.write("opt/say/package.toml", say);
        }
        home.write("opt/assistant/package.toml", &good());
        let mut client = Client::connect(packaged::core(&home));
        client.hello().await;
        let schema = whole(&mut client, "s1").await;
        assert!(
            rows(&schema, "say.voice")
                .iter()
                .all(|one| one["package"] != "assistant"),
            "{case}：{schema}"
        );
        assert_eq!(
            rows(&schema, "assistant.wake").len(),
            1,
            "{case}：助手自己的项照画"
        );
        let listed = client.call("l1", "package.list", json!({})).await;
        let entry = listed["result"]["packages"]
            .as_array()
            .expect("有")
            .iter()
            .find(|one| one["package"] == "assistant")
            .cloned()
            .expect("列着");
        assert!(entry.get("code").is_none(), "{case}：不报错：{entry}");
    }
}

#[tokio::test]
async fn a_wrong_reference_cannot_be_installed() {
    let home = Home::new();
    let mut client = Client::connect(served(&home));
    client.hello().await;
    let say = home.work.join("say");
    std::fs::create_dir_all(&say).expect("建得了");
    std::fs::write(say.join("package.toml"), SAY).expect("写得进");
    let installed = client
        .call("i0", "package.install", json!({"path": say}))
        .await;
    assert_eq!(installed["result"]["package"], "say", "{installed}");

    let folder = home.work.join("assistant");
    std::fs::create_dir_all(&folder).expect("建得了");
    for (case, voice) in [
        ("不是依赖的包", "from = \"tts.voice\""),
        ("依赖的包没有这一项", "from = \"say.pitch\""),
        ("类型对不上", "from = \"say.voice\"\ntype = \"int\""),
    ] {
        std::fs::write(folder.join("package.toml"), assistant(voice)).expect("写得进");
        for (id, preview) in [("p1", true), ("i1", false)] {
            let reply = client
                .call(
                    id,
                    "package.install",
                    json!({"path": folder, "preview": preview}),
                )
                .await;
            assert_eq!(
                reason(&reply),
                Some("package_invalid"),
                "{case}（看一眼 {preview}）：{reply}"
            );
            assert!(
                reply["error"]["data"]["problem"]
                    .as_str()
                    .is_some_and(
                        |said| said.contains("settings.voice.from") && said.contains("[depends]")
                    ),
                "{case}：照 bad_setting_ref 那一句说：{reply}"
            );
            assert_eq!(reply["error"]["data"]["line"], 13, "{case}：from 那一行");
        }
        assert!(
            !home.root.packages().join("assistant").exists(),
            "{case}：什么都没放"
        );
    }

    std::fs::write(folder.join("package.toml"), good()).expect("写得进");
    let reply = client
        .call("i2", "package.install", json!({"path": folder}))
        .await;
    assert_eq!(reply["result"]["package"], "assistant", "{reply}");
    let schema = whole(&mut client, "s1").await;
    assert_eq!(rows(&schema, "say.voice").len(), 2, "装上就画：{schema}");

    // 依赖升级、新版里没了那一项：照装，助手那一行不画了。
    std::fs::write(say.join("package.toml"), SAY_WITHOUT_VOICE).expect("写得进");
    let upgraded = client
        .call("i3", "package.install", json!({"path": say}))
        .await;
    assert_eq!(upgraded["result"]["package"], "say", "{upgraded}");
    let schema = whole(&mut client, "s2").await;
    assert!(rows(&schema, "say.voice").is_empty(), "{schema}");
    assert_eq!(rows(&schema, "assistant.wake").len(), 1, "{schema}");
}
