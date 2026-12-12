//! 运行状态行的词（施工 RW-1，`internal/blueprint/status-words.md`）：真核心走一遍。`status.words` 交出厂词包、装上的只带词的包、
//! 自定义词合好的一份，照连接的语言；装、开关包、改自定义词以后订阅了配置的连接收到 `status.words.changed`，没变的不推；
//! 都关了、没有自定义词的是空的；起来时把以前两个头各自的那几项并进来。

use std::time::Duration;

use serde_json::{Value, json};

use crate::support::*;
use miyu_session::testkit::Script;

/// 只带词的包：每一档都加一个、30 秒那一档再加一个，英文不写。
const CATS: &str = "[package]\nname = { zh = \"猫猫词\", en = \"Cat words\" }\n\n[status_words]\nzh = [\"喵\"]\n\n[[status_words.tiers]]\nafter = 30\nzh = [\"还在蹲\"]\n";

async fn connected(home: &Home) -> Client {
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    client
}

/// `status.words` 的回应，出错的当场红。
async fn words(client: &mut Client, params: Value) -> Value {
    let reply = client.call("w", "status.words", params).await;
    reply
        .get("result")
        .cloned()
        .unwrap_or_else(|| panic!("{reply}"))
}

/// 每一档的词，照先后。
fn tiers(words: &Value) -> Vec<Vec<String>> {
    words["tiers"]
        .as_array()
        .unwrap_or_else(|| panic!("{words}"))
        .iter()
        .map(|tier| {
            tier["words"]
                .as_array()
                .unwrap_or_else(|| panic!("{tier}"))
                .iter()
                .map(|word| word.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .collect()
}

/// 读到下一条 `status.words.changed` 为止，交回它的 `params`；别的推送跳过，最多 60 秒。
async fn changed(client: &mut Client) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let message = client
            .next_within(left)
            .await
            .unwrap_or_else(|| panic!("等不到 status.words.changed"));
        if message["method"] == "status.words.changed" {
            return message["params"].clone();
        }
    }
}

/// 一段时间里有没有推 `status.words.changed`。
async fn pushed_within(client: &mut Client, wait: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    while let Some(message) = client
        .next_within(deadline.saturating_duration_since(tokio::time::Instant::now()))
        .await
    {
        if message["method"] == "status.words.changed" {
            return true;
        }
    }
    false
}

async fn set_custom(client: &mut Client, value: Value) {
    let reply = client
        .call(
            "c",
            "config.set",
            json!({"changes": [{"key": "ui.status_words", "value": value}]}),
        )
        .await;
    assert!(reply["result"].is_object(), "{reply}");
}

#[tokio::test]
async fn the_shipped_pack_then_custom_words_in_the_connection_language() {
    let home = Home::new();
    let mut client = connected(&home).await;
    let zh = words(&mut client, json!({})).await;
    assert_eq!(zh["language"], "zh");
    assert_eq!(zh["dwell_ms"], json!([12000, 20000]));
    assert_eq!(zh["quiet_ms"], 2000);
    assert_eq!(zh["idle_ms"], json!([30000, 45000]));
    let afters: Vec<&Value> = zh["tiers"]
        .as_array()
        .expect("有档")
        .iter()
        .map(|tier| &tier["after"])
        .collect();
    assert_eq!(afters, [&json!(0), &json!(30), &json!(90)]);
    let shipped = tiers(&zh);
    assert!(shipped[0].contains(&"深度求索".to_string()), "{zh}");
    assert!(shipped.iter().all(|tier| !tier.is_empty()));
    let en = words(&mut client, json!({"language": "en"})).await;
    assert!(tiers(&en)[0].contains(&"Thinking".to_string()), "{en}");

    set_custom(&mut client, json!(["自一", "思考中"])).await;
    let custom = tiers(&words(&mut client, json!({})).await);
    // 「思考中」出厂 0 秒那一档已经有：那一档只多「自一」，别的档两个都接在最后。
    assert_eq!(custom[0].last().map(String::as_str), Some("自一"));
    assert_eq!(custom[0].len(), shipped[0].len() + 1, "不重复");
    for (with, without) in custom.iter().zip(&shipped).skip(1) {
        assert_eq!(
            with[without.len()..],
            ["自一".to_string(), "思考中".to_string()]
        );
    }
    let refused = client
        .call("b", "status.words", json!({"language": "ZH"}))
        .await;
    assert_eq!(reason(&refused), Some("bad_params"), "{refused}");
}

#[tokio::test]
async fn a_words_only_pack_joins_after_the_shipped_one_and_leaves_when_disabled() {
    let home = Home::new();
    home.write("opt/cats/package.toml", CATS);
    let mut client = connected(&home).await;
    let subscribed = client
        .call("s", "subscribe", json!({"stream": "config"}))
        .await;
    assert_eq!(subscribed["result"], json!({}), "{subscribed}");
    let both = tiers(&words(&mut client, json!({})).await);
    assert_eq!(both[0].last().map(String::as_str), Some("喵"));
    assert_eq!(
        both[1][both[1].len() - 2..],
        ["喵".to_string(), "还在蹲".to_string()]
    );
    let en = tiers(&words(&mut client, json!({"language": "en"})).await);
    assert!(en.iter().flatten().all(|word| word != "喵"), "只写了中文");

    // 停用这个包：推一份没有它的。
    let reply = client
        .call("d", "package.disable", json!({"package": "cats"}))
        .await;
    assert!(reply["result"].is_object(), "{reply}");
    let pushed = changed(&mut client).await;
    assert_eq!(pushed["language"], "zh");
    assert!(tiers(&pushed).iter().flatten().all(|word| word != "喵"));
    assert_eq!(
        pushed,
        words(&mut client, json!({})).await,
        "推的和问的一样"
    );

    // 出厂的也停：只剩自定义词；再清掉自定义词：每一档都是空的。
    let reply = client
        .call("d2", "package.disable", json!({"package": "status-words"}))
        .await;
    assert!(reply["result"].is_object(), "{reply}");
    changed(&mut client).await;
    set_custom(&mut client, json!(["自一"])).await;
    assert_eq!(
        tiers(&changed(&mut client).await),
        vec![vec!["自一".to_string()]; 3]
    );
    set_custom(&mut client, json!([])).await;
    assert_eq!(
        tiers(&changed(&mut client).await),
        vec![Vec::<String>::new(); 3]
    );

    // 改了不相干的配置：词没变，不推。
    let reply = client
        .call(
            "u",
            "config.set",
            json!({"changes": [{"key": "ui.startup", "value": "recent"}]}),
        )
        .await;
    assert!(reply["result"].is_object(), "{reply}");
    assert!(!pushed_within(&mut client, Duration::from_millis(500)).await);
}

#[tokio::test]
async fn installing_a_words_only_folder_pushes_its_words() {
    let home = Home::new();
    let folder = home.work.join("cats");
    std::fs::create_dir_all(&folder).expect("建得了");
    std::fs::write(folder.join("package.toml"), CATS).expect("写得进");
    let mut client = connected(&home).await;
    client
        .call("s", "subscribe", json!({"stream": "config"}))
        .await;
    let path = folder.to_string_lossy();
    let installed = client
        .call("i", "package.install", json!({"path": path}))
        .await;
    assert!(
        installed.get("error").is_none(),
        "只带词的包装得上：{installed}"
    );
    let pushed = changed(&mut client).await;
    assert_eq!(tiers(&pushed)[0].last().map(String::as_str), Some("喵"));
    let removed = client
        .call("r", "package.remove", json!({"package": "cats"}))
        .await;
    assert!(removed.get("error").is_none(), "{removed}");
    let pushed = changed(&mut client).await;
    assert!(tiers(&pushed).iter().flatten().all(|word| word != "喵"));
}

#[tokio::test]
async fn the_old_head_words_move_in_when_the_core_starts() {
    let home = Home::new();
    home.write(
        "etc/config.toml",
        "[web]\nstatus_words = [\"甲\", \"乙\"]\nstatus_words_only = true\n\n[tui]\nstatus_words = [\"乙\", \"丙\"]\nstatus_words_only = false\n",
    );
    let core = home.core(&Script::new([]));
    core.move_status_words().await;
    let text = std::fs::read_to_string(home.root.path().join("etc/config.toml")).expect("在");
    assert_eq!(text, "[ui]\nstatus_words = [\"甲\", \"乙\", \"丙\"]\n");
    let mut client = Client::connect(core);
    client.hello().await;
    // 以前开着「只用自定义词」：出厂词包停了，效果照旧。
    let words = words(&mut client, json!({})).await;
    assert_eq!(
        tiers(&words),
        vec![vec!["甲".to_string(), "乙".to_string(), "丙".to_string()]; 3]
    );
    let listed = client.call("l", "package.list", json!({})).await;
    let shipped = listed["result"]["packages"]
        .as_array()
        .expect("列得出")
        .iter()
        .find(|item| item["package"] == "status-words")
        .cloned()
        .unwrap_or_else(|| panic!("{listed}"));
    assert_eq!(shipped["enabled"], false, "{shipped}");
}
