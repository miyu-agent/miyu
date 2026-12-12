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

/// 查出厂词包 `status-words` 在 `package.list` 里的 `enabled`。
async fn shipped_enabled(client: &mut Client) -> bool {
    let listed = client.call("l", "package.list", json!({})).await;
    listed["result"]["packages"]
        .as_array()
        .expect("列得出")
        .iter()
        .find(|item| item["package"] == "status-words")
        .and_then(|item| item["enabled"].as_bool())
        .unwrap_or_else(|| panic!("{listed}"))
}

#[tokio::test]
async fn two_heads_overlap_preserves_comments_and_other_keys() {
    let home = Home::new();
    home.write(
        "etc/config.toml",
        "# 顶部注释\n[ui]\nlanguage = \"zh\"\n\n# 网页配置\n[web]\nstatus_words = [\"甲\", \"乙\"]\nstatus_words_only = false\ntheme = \"night\" # 保留行尾注释\n\n[tui]\nstatus_words = [\"乙\", \"丙\"]\n",
    );
    let core = home.core(&Script::new([]));
    core.move_status_words().await;
    let text = std::fs::read_to_string(home.root.path().join("etc/config.toml")).expect("在");
    assert_eq!(
        text,
        "# 顶部注释\n[ui]\nlanguage = \"zh\"\nstatus_words = [\"甲\", \"乙\", \"丙\"]\n\n# 网页配置\n[web]\ntheme = \"night\" # 保留行尾注释\n"
    );
    let mut client = Client::connect(core);
    client.hello().await;
    assert!(shipped_enabled(&mut client).await, "没开只用自定义词");
}

#[tokio::test]
async fn only_one_head_has_words() {
    let home = Home::new();
    home.write("etc/config.toml", "[tui]\nstatus_words = [\"独苗\"]\n");
    let core = home.core(&Script::new([]));
    core.move_status_words().await;
    let text = std::fs::read_to_string(home.root.path().join("etc/config.toml")).expect("在");
    assert_eq!(text, "[ui]\nstatus_words = [\"独苗\"]\n");
    let mut client = Client::connect(core);
    client.hello().await;
    assert!(shipped_enabled(&mut client).await);
    let got = words(&mut client, json!({})).await;
    assert_eq!(tiers(&got)[0].last().map(String::as_str), Some("独苗"));
}

#[tokio::test]
async fn only_custom_words_with_empty_words_keeps_shipped_pack() {
    let home = Home::new();
    home.write(
        "etc/config.toml",
        "[web]\nstatus_words = []\nstatus_words_only = true\n",
    );
    let core = home.core(&Script::new([]));
    core.move_status_words().await;
    let text = std::fs::read_to_string(home.root.path().join("etc/config.toml")).expect("在");
    assert_eq!(text, "");
    let mut client = Client::connect(core);
    client.hello().await;
    assert!(shipped_enabled(&mut client).await, "没词时不停出厂词包");
    let got = words(&mut client, json!({})).await;
    assert!(!tiers(&got)[0].is_empty(), "照旧有出厂词");
}

#[tokio::test(flavor = "current_thread")]
async fn wrong_type_old_values_stay_untouched_and_warn_without_user_content() {
    let memory = miyu_log::Memory::new();
    let _logging = tracing::subscriber::set_default(miyu_log::subscriber(
        memory.clone(),
        miyu_log::LevelFilter::INFO,
        None,
    ));
    let home = Home::new();
    let secret = "秘词_DO_NOT_LOG_991";
    let initial = format!(
        "# 注释保留\n[web]\nstatus_words = \"{secret}\"\nstatus_words_only = \"yes\"\ntheme = \"night\"\n\n[tui]\nstatus_words = [\"合法词\"]\n"
    );
    home.write("etc/config.toml", &initial);
    let core = home.core(&Script::new([]));
    core.move_status_words().await;
    let after = std::fs::read_to_string(home.root.path().join("etc/config.toml")).expect("在");
    // 类型不对的旧键原样留着不删；合法的照常并进 `ui.status_words` 并删掉旧键。
    assert!(
        after.contains(&format!("status_words = \"{secret}\"")),
        "类型不对的旧词原样留着：{after}"
    );
    assert!(
        after.contains("status_words_only = \"yes\""),
        "类型不对的开关原样留着：{after}"
    );
    assert!(after.contains("# 注释保留"), "注释还在：{after}");
    assert!(after.contains("theme = \"night\""), "别的键还在：{after}");
    assert!(
        after.contains("[ui]\nstatus_words = [\"合法词\"]"),
        "合法词并进去了：{after}"
    );
    assert!(!after.contains("[tui]"), "合法旧键删了：{after}");
    // 打了告警日志，且不含用户写的具体内容。
    let lines = memory.lines();
    assert!(
        lines.iter().any(|line| line.contains("WARN")
            && line.contains("web.status_words")
            && !line.contains(secret)),
        "应记一条不含用户内容的告警：{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("WARN")
            && line.contains("web.status_words_only")
            && !line.contains("yes")),
        "应记一条不含用户内容的告警：{lines:?}"
    );
    assert!(
        lines.iter().all(|line| !line.contains(secret)),
        "任何日志都不许带用户内容：{lines:?}"
    );
    // 再启动一次：配置文件字节不变。
    let second = home.core(&Script::new([]));
    second.move_status_words().await;
    let again = std::fs::read_to_string(home.root.path().join("etc/config.toml")).expect("在");
    assert_eq!(again, after, "重复跑字节不变");
}

#[tokio::test]
async fn failed_switch_off_converges_on_restart_and_stays_idempotent() {
    let home = Home::new();
    home.write(
        "etc/config.toml",
        "# 注释\n[web]\nstatus_words = [\"甲\", \"乙\"]\nstatus_words_only = true\ntheme = \"night\"\n",
    );
    // 第一次启动：让停包写 `etc/extensions.json` 失败。
    let switches = home.root.extensions_file();
    std::fs::create_dir_all(switches.join("blocked")).expect("建得了");
    let first = home.core(&Script::new([]));
    first.move_status_words().await;
    drop(first);

    // 解除阻塞，第二次启动：出厂词包应当被停用，旧键清干净。
    std::fs::remove_dir_all(&switches).expect("删得掉");
    let second = home.core(&Script::new([]));
    second.move_status_words().await;
    let after_second = std::fs::read(home.root.path().join("etc/config.toml")).expect("在");
    let text = String::from_utf8(after_second.clone()).expect("UTF-8");
    assert_eq!(
        text,
        "# 注释\n[web]\ntheme = \"night\"\n\n[ui]\nstatus_words = [\"甲\", \"乙\"]\n"
    );
    let mut client = Client::connect(second);
    client.hello().await;
    assert!(
        !shipped_enabled(&mut client).await,
        "重启后出厂词包应已停用"
    );
    let got = words(&mut client, json!({})).await;
    assert_eq!(
        tiers(&got),
        vec![vec!["甲".to_string(), "乙".to_string()]; 3]
    );
    drop(client);

    // 第三次启动：配置文件字节一字不变。
    let third = home.core(&Script::new([]));
    third.move_status_words().await;
    let after_third = std::fs::read(home.root.path().join("etc/config.toml")).expect("在");
    assert_eq!(after_third, after_second, "再重启配置字节不变");
}

#[tokio::test]
async fn re_enabling_shipped_pack_after_migration_survives_restart() {
    let home = Home::new();
    home.write(
        "etc/config.toml",
        "[web]\nstatus_words = [\"甲\"]\nstatus_words_only = true\n",
    );
    // 第一次启动完成迁移，出厂词包停用。
    let first = home.core(&Script::new([]));
    first.move_status_words().await;
    let mut client = Client::connect(first);
    client.hello().await;
    assert!(!shipped_enabled(&mut client).await);

    // 用户自己重新打开出厂词包。
    let toggled = client
        .call("e", "package.enable", json!({"package": "status-words"}))
        .await;
    assert!(toggled.get("error").is_none(), "{toggled}");
    assert!(shipped_enabled(&mut client).await);
    drop(client);

    // 再重启核心：出厂词包必须保持打开，不能被迁移再关掉。
    let second = home.core(&Script::new([]));
    second.move_status_words().await;
    let mut client = Client::connect(second);
    client.hello().await;
    assert!(
        shipped_enabled(&mut client).await,
        "用户重新打开出厂词包后重启不许再关掉"
    );
}
