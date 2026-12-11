//! 人格的深色背景图（施工 P-18，`internal/blueprint/personas.md`「主题色、背景图」）：真核心走一遍。深色那张照背景图的办法
//! 存成 `background_dark.*`，`persona.set` 的 `background_dark` 换、删，`persona.background_dark` 读；它的焦点写进
//! `[appearance] background_dark_focus`。两张各是各的，改一张不动另一张。

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::attach::png;
use crate::support::*;

async fn connected(home: &Home) -> Client {
    let mut client = Client::connect(crate::support::packaged::core(home));
    client.hello().await;
    client
}

/// 传一份内容，交回它的哈希。
async fn put(client: &mut Client, bytes: &[u8], name: &str) -> String {
    let reply = client
        .call(
            "p",
            "blob.put",
            json!({"data": STANDARD.encode(bytes), "name": name}),
        )
        .await;
    reply["result"]["blob"]
        .as_str()
        .unwrap_or_else(|| panic!("{reply}"))
        .to_string()
}

async fn set(client: &mut Client, params: Value) -> Value {
    client.call("s", "persona.set", params).await
}

/// 下面那一层（装着的样本包）里的人格 `base`：一张浅色背景图 `light`、一张深色背景图 `dark`。
fn base(home: &Home, light: &[u8], dark: &[u8]) {
    crate::support::packaged::samples(home);
    home.write(
        "opt/samples/personas/base/persona.toml",
        "[persona]\nname = \"底\"\n",
    );
    let dir = home.root.path().join("opt/samples/personas/base");
    std::fs::write(dir.join("background.png"), light).expect("写得进");
    std::fs::write(dir.join("background_dark.png"), dark).expect("写得进");
}

/// 家目录那一层的 `persona.toml`。
fn mine(home: &Home) -> Option<String> {
    std::fs::read_to_string(home.root.personas().join("base/persona.toml")).ok()
}

/// 列出来的 `base` 那一格。
async fn row(client: &mut Client) -> Value {
    let listed = client.call("l", "persona.list", json!({})).await;
    listed["result"]["personas"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .find(|row| row["persona"] == "base")
        .cloned()
        .expect("列出来了")
}

/// 读回来的图：版本和字节。
async fn read(client: &mut Client, method: &str, field: &str) -> (Value, Vec<u8>) {
    let read = client.call("r", method, json!({"persona": "base"})).await;
    let bytes = STANDARD
        .decode(
            read["result"]["data"]
                .as_str()
                .unwrap_or_else(|| panic!("{read}")),
        )
        .expect("是 base64");
    (read["result"][field].clone(), bytes)
}

#[tokio::test]
async fn a_dark_background_is_set_read_and_unset_back_to_the_layer_below() {
    let home = Home::new();
    let (light, lower) = (png(64, 64), png(48, 27));
    base(&home, &light, &lower);
    let mut client = connected(&home).await;
    let before = client
        .call("g", "persona.get", json!({"persona": "base"}))
        .await;
    let light_version = before["result"]["background"].clone();
    let lower_version = before["result"]["background_dark"]
        .as_str()
        .unwrap_or_else(|| panic!("下面那一层的深色图：{before}"))
        .to_string();
    assert_ne!(json!(lower_version), light_version, "两张各是各的");
    assert_eq!(before["result"]["background_dark_focus"], Value::Null);

    // 比头像的上限大、在背景图的上限以内。
    let wide = png(4096, 2304);
    let blob = put(&mut client, &wide, "dark.png").await;
    let changed = set(
        &mut client,
        json!({"persona": "base", "background_dark": {"blob": blob, "expect": null}}),
    )
    .await;
    let version = changed["result"]["background_dark"]
        .as_str()
        .unwrap_or_else(|| panic!("{changed}"))
        .to_string();
    assert_ne!(version, lower_version);
    assert_eq!(
        changed["result"]["background"], light_version,
        "浅色那张不动"
    );
    let home_dir = home.root.personas().join("base");
    assert!(home_dir.join("background_dark.png").is_file());
    assert!(!home_dir.join("background.png").exists(), "浅色那张没写");

    assert_eq!(
        read(&mut client, "persona.background_dark", "background_dark").await,
        (json!(version), wide)
    );
    assert_eq!(
        read(&mut client, "persona.background", "background").await,
        (light_version, light),
        "读浅色的照旧是浅色那张"
    );
    assert_eq!(row(&mut client).await["background_dark"], json!(version));

    let stale = set(
        &mut client,
        json!({"persona": "base", "background_dark": {"unset": true, "expect": lower_version}}),
    )
    .await;
    assert_eq!(reason(&stale), Some("persona_conflict"), "{stale}");
    let unset = set(
        &mut client,
        json!({"persona": "base", "background_dark": {"unset": true, "expect": version}}),
    )
    .await;
    assert_eq!(
        unset["result"]["background_dark"],
        json!(lower_version),
        "回到下面那一层的：{unset}"
    );
    assert!(!home_dir.join("background_dark.png").exists());
}

#[tokio::test]
async fn wrong_dark_backgrounds_are_refused_and_nothing_is_written() {
    let home = Home::new();
    base(&home, &png(64, 64), &png(48, 27));
    let mut client = connected(&home).await;
    let text = put(&mut client, b"just words\n", "a.txt").await;
    let tall = put(&mut client, &png(10, 5000), "tall.png").await;
    for (dark, reason_code) in [
        (json!({"blob": text}), "background_not_image"),
        (json!({"blob": tall}), "background_too_big"),
        (json!({}), "bad_params"),
        (json!({"unset": false}), "bad_params"),
    ] {
        let reply = set(
            &mut client,
            json!({"persona": "base", "background_dark_focus": [10, 20], "background_dark": dark.clone()}),
        )
        .await;
        assert_eq!(reason(&reply), Some(reason_code), "{dark}：{reply}");
        if reason_code == "background_too_big" {
            assert_eq!(
                (
                    reply["error"]["data"]["height"].clone(),
                    reply["error"]["data"]["max_side"].clone(),
                    reply["error"]["data"]["max_bytes"].clone(),
                ),
                (json!(5000), json!(4096), json!(5 * 1024 * 1024))
            );
        }
    }
    assert!(
        !home.root.personas().join("base").exists(),
        "图不合规矩，一起改的焦点也没写"
    );
    let only_picture = set(&mut client, json!({"background_dark": {"unset": true}})).await;
    assert_eq!(
        reason(&only_picture),
        Some("bad_params"),
        "只换图的要写编号：{only_picture}"
    );
    let none = client
        .call("n", "persona.background_dark", json!({"persona": "nobody"}))
        .await;
    assert_eq!(reason(&none), Some("unknown_persona"), "{none}");
}

/// 深色背景图的焦点：写、列、经 `changes` 改、删，浅色那张的焦点不动；写错的、和 `changes` 撞了的拒，什么都不写；
/// `changes` 写错的照文件查，照连接的语言说键名。
#[tokio::test]
async fn the_dark_focus_is_set_changed_listed_and_unset() {
    let home = Home::new();
    base(&home, &png(64, 64), &png(48, 27));
    let mut client = connected(&home).await;
    let changed = set(
        &mut client,
        json!({"persona": "base", "background_focus": [20, 80], "background_dark_focus": [70, 30]}),
    )
    .await;
    assert_eq!(
        (
            changed["result"]["background_focus"].clone(),
            changed["result"]["background_dark_focus"].clone()
        ),
        (json!([20, 80]), json!([70, 30])),
        "{changed}"
    );
    assert_eq!(
        mine(&home).as_deref(),
        Some("[appearance]\nbackground_focus = [20, 80]\nbackground_dark_focus = [70, 30]\n")
    );
    assert_eq!(
        row(&mut client).await["background_dark_focus"],
        json!([70, 30])
    );
    let via_changes = set(
        &mut client,
        json!({"persona": "base", "changes": [{"key": "appearance.background_dark_focus", "value": [0, 100]}]}),
    )
    .await;
    assert_eq!(
        via_changes["result"]["background_dark_focus"],
        json!([0, 100]),
        "{via_changes}"
    );
    let unset = set(
        &mut client,
        json!({"persona": "base", "background_dark_focus": {"unset": true}}),
    )
    .await;
    assert_eq!(
        (
            unset["result"]["background_dark_focus"].clone(),
            unset["result"]["background_focus"].clone()
        ),
        (Value::Null, json!([20, 80])),
        "只删深色那张的：{unset}"
    );
    let before = mine(&home);
    for wrong in [
        json!({"persona": "base", "background_dark_focus": [50]}),
        json!({"persona": "base", "background_dark_focus": [50, 101]}),
        json!({"persona": "base", "background_dark_focus": "center"}),
        json!({"persona": "base", "background_dark_focus": {"unset": false}}),
        json!({"persona": "base", "background_dark_focus": [1, 2], "changes": [{"key": "appearance.background_dark_focus", "value": [3, 4]}]}),
    ] {
        let reply = set(&mut client, wrong.clone()).await;
        assert_eq!(reason(&reply), Some("bad_params"), "{wrong}：{reply}");
    }
    let bad_changes = set(
        &mut client,
        json!({"persona": "base", "changes": [{"key": "appearance.background_dark_focus", "value": [1, 2, 3]}]}),
    )
    .await;
    assert_eq!(
        reason(&bad_changes),
        Some("persona_invalid"),
        "{bad_changes}"
    );
    assert_eq!(
        bad_changes["error"]["data"]["message"],
        "appearance.background_dark_focus 必须是 [x, y] 格式，x 和 y 都是 0 到 100 之间的整数",
        "照这个连接的语言说哪里错了"
    );
    assert_eq!(mine(&home), before, "什么都没写");
}

#[tokio::test]
async fn a_new_persona_can_start_with_only_a_dark_focus() {
    let home = Home::new();
    let mut client = connected(&home).await;
    let made = set(&mut client, json!({"background_dark_focus": [40, 60]})).await;
    assert_eq!(
        made["result"]["background_dark_focus"],
        json!([40, 60]),
        "{made}"
    );
    assert_eq!(
        (
            made["result"]["background"].clone(),
            made["result"]["background_dark"].clone()
        ),
        (Value::Null, Value::Null)
    );
}
