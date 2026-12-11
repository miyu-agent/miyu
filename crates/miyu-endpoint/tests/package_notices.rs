//! 扩展给人发通知（施工 VL-1，`internal/blueprint/extensions.md`「给人的通知」）：`notice.post` 要批过 `notify`，头调回
//! `not_an_extension`；编号不是自己包的、包的字里没有、字段对不上的 `bad_params`；推给订了 `notices` 的头，照各自连接的语言
//! 换成字、标题是包的名字；同一句 10 分钟内第二次回 `posted: false`、不推，拨过 10 分钟再推。

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use miyu_session::testkit::Script;
use miyu_tool::Catalog;

use crate::support::clock::Hand;
use crate::support::extensions::*;
use crate::support::served::replies;
use crate::support::*;

/// 钟从这一刻起：2026-12-11T00:00:00Z。
const START: i64 = 1_796_947_200_000;

/// 一句通知：额度用完了。
const QUOTA: &str =
    r#"ask:notice.post:{"key":"software/chime/quota","fields":{"provider":"MiniMax"}}"#;

/// 照语言 `locale` 握手、订阅 `notices` 的头。
async fn watching(core: &Arc<miyu_endpoint::Core>, locale: &str) -> Client {
    let mut client = Client::connect(Arc::clone(core));
    let hello = client
        .call(
            "h",
            "hello",
            json!({"protocol": [1, 1], "head": {"kind": "test", "version": "0.0.0"},
                   "locale": locale, "caps": {"input": true}, "token": TOKEN}),
        )
        .await;
    assert!(hello.get("error").is_none(), "{hello}");
    let subscribed = client
        .call("n", "subscribe", json!({"stream": "notices"}))
        .await;
    assert!(subscribed.get("error").is_none(), "{subscribed}");
    client
}

/// 读到一条 `notice` 为止，最多 60 秒。
async fn notice(client: &mut Client) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        let message = client
            .next_within(left)
            .await
            .unwrap_or_else(|| panic!("等不到通知"));
        if message["method"] == "notice" {
            return message["params"].clone();
        }
    }
}

/// 这一小段时间里没有 `notice`。
async fn quiet(client: &mut Client) {
    while let Some(message) = client.next_within(Duration::from_millis(300)).await {
        assert_ne!(message["method"], "notice", "不该推：{message}");
    }
}

#[tokio::test]
async fn an_extension_notice_is_said_in_each_head_s_language_once_every_ten_minutes() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "chime");
    let (start, later) = (home.work.join("start"), home.work.join("later"));
    let pause = |at: &std::path::Path| format!("pause:{}", at.display());
    install_asking(
        &home,
        "chime",
        &program.name(),
        "always",
        &steps(&[
            &step,
            "hello",
            &pause(&start),
            QUOTA,
            QUOTA,
            &pause(&later),
            QUOTA,
            r#"ask:notice.post:{"key":"software/other/quota","fields":{"provider":"x"}}"#,
            r#"ask:notice.post:{"key":"software/chime/missing"}"#,
            r#"ask:notice.post:{"key":"software/chime/quota"}"#,
            r#"ask:notice.post:{"key":"software/chime/quota","fields":{"provider":"x"},"more":1}"#,
            "wait",
        ]),
        &["notify"],
    );
    approve(&home, "chime", &["notify"]);
    home.write(
        "opt/chime/human/en.json",
        r#"{"said": {"quota": "{provider} balance is used up"}}"#,
    );
    home.write(
        "opt/chime/human/zh.json",
        r#"{"said": {"quota": "{provider} 的余额用完了"}}"#,
    );
    let hand = Hand::at(START);
    let core = Arc::new(
        home.core_full(&Script::new([]), Catalog::default(), None, TOKEN)
            .with_extension_timing(quick())
            .with_clock(Arc::clone(&hand) as Arc<dyn miyu_endpoint::schedules::Clock>),
    );
    core.start_extensions();
    let mut zh = watching(&core, "zh-CN").await;
    let mut en = watching(&core, "en-US").await;
    let head = zh
        .call("p", "notice.post", json!({"key": "software/chime/quota"}))
        .await;
    assert_eq!(
        head["error"]["data"]["reason"], "not_an_extension",
        "{head}"
    );

    std::fs::write(&start, "").expect("写得进");
    let got = replies(&path, 3).await;
    assert_eq!(got[1]["result"], json!({"posted": true}), "{got:?}");
    assert_eq!(
        got[2]["result"],
        json!({"posted": false}),
        "10 分钟内第二次不推：{got:?}"
    );
    let told = notice(&mut zh).await;
    assert_eq!(
        told,
        json!({"kind": "package", "package": "chime", "title": "回声",
               "text": "MiniMax 的余额用完了", "at": "2026-12-11T00:00:00.000Z"}),
        "中文的头照中文"
    );
    let told = notice(&mut en).await;
    assert_eq!(told["title"], "Echo", "{told}");
    assert_eq!(
        told["text"], "MiniMax balance is used up",
        "英文的头照英文：{told}"
    );
    quiet(&mut zh).await;

    hand.advance(10 * 60 * 1000);
    std::fs::write(&later, "").expect("写得进");
    let got = replies(&path, 8).await;
    assert_eq!(
        got[3]["result"],
        json!({"posted": true}),
        "满 10 分钟再推：{got:?}"
    );
    let told = notice(&mut zh).await;
    assert_eq!(told["text"], "MiniMax 的余额用完了", "{told}");
    for (at, field) in [(4, "key"), (5, "key"), (6, "fields")] {
        assert_eq!(got[at]["error"]["data"]["reason"], "bad_params", "{got:?}");
        assert_eq!(got[at]["error"]["data"]["field"], field, "{got:?}");
    }
    assert_eq!(
        got[7]["error"]["data"]["reason"], "bad_params",
        "多写格的：{got:?}"
    );
    quiet(&mut zh).await;
}

#[tokio::test]
async fn an_extension_without_notify_is_asked_for_approval() {
    let home = Home::new();
    let program = Program::new();
    let (path, step) = record(&home, "mute");
    install(
        &home,
        "mute",
        &program.name(),
        "always",
        &steps(&[&step, "hello", QUOTA, "wait"]),
    );
    let core = core(&home, quick());
    let got = replies(&path, 2).await;
    assert_eq!(
        got[1]["error"]["data"]["reason"], "needs_approval",
        "{got:?}"
    );
    assert_eq!(
        got[1]["error"]["data"]["capabilities"],
        json!(["notify"]),
        "{got:?}"
    );
    drop(core);
}
