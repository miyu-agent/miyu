//! 一次性入口另定的思考强度（施工 MC-2，`internal/blueprint/models.md`「怎么走」第十一条第 3 条、第十二条第 4 条）：
//! `Ask::effort` 照会话记的那一档的规矩判，每挑一个候选判一次：那个模型这时有这一档的照它，没有的照它配置的最终值，
//! 配置也没有的不带。池里的成员、出错换过去的、旁路请求退到的后备各判各的。没定的请求体逐字节不变。
//!
//! 假服务器在本机回环上，档案是空的、没有目录：档位全照手写的 `reasoning`；`off` 没有档案写的开关，发
//! `"reasoning_effort":"none"`。

use std::time::Duration;

use serde_json::{Value, json};

use crate::support::calling::{asking, blobs, body, entry, frozen, limited};
use crate::support::routing::{hellos, routes};
use miyu_http::testkit::{Reply, Server};
use miyu_models::side::ORGANIZE;
use miyu_session::{Ask, Routes, TurnConfig};

/// 两家：`a` 在 `first`，`a/m` 有 `off`、`low`、`high`，配置的默认是 `high`；`b` 在 `second`，`b/n` 有 `high`、`max`，
/// 没有默认。轮换的池 `p` 是两个都有，钉住的池 `q` 先 `b/n` 后 `a/m`，`normal` 池的成员照 `normal` 写。`models.chat` 是
/// `a/m`。
fn config(first: &Server, second: &Server, normal: &str) -> TurnConfig {
    frozen(
        &format!(
            "[providers.a]\ndriver = \"openai-chat\"\nbase_url = \"{}\"\n\n\
             [providers.a.models.m]\nreasoning = [\"off\", \"low\", \"high\"]\neffort = \"high\"\n\n\
             [providers.b]\ndriver = \"openai-chat\"\nbase_url = \"{}\"\n\n\
             [providers.b.models.n]\nreasoning = [\"high\", \"max\"]\n\n\
             [pools.p]\nmodels = [\"a/m\", \"b/n\"]\nstrategy = \"rotate\"\n\n\
             [pools.q]\nmodels = [\"b/n\", \"a/m\"]\nstrategy = \"pin\"\n\n\
             [pools.normal]\nmodels = [{normal}]\n\n[models]\nchat = \"a/m\"\n",
            first.base_url, second.base_url
        ),
        &[],
    )
}

fn plain() -> Routes {
    routes(json!({}), Duration::from_secs(60))
}

/// 问一句：引用 `model`，另定的一档 `effort`。
fn ask(model: Option<&str>, effort: Option<&str>) -> Ask {
    Ask {
        effort: effort.map(str::to_string),
        ..asking(model, "judge", "hi")
    }
}

/// 第 `at` 个请求带的 `reasoning_effort`；没带的是 `Null`。
fn effort(server: &Server, at: usize) -> Value {
    body(server, at)
        .get("reasoning_effort")
        .cloned()
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn a_level_the_model_has_goes_out_and_one_it_lacks_follows_the_config() {
    let first = Server::start(hellos(3)).await;
    let second = Server::start(hellos(2)).await;
    let config = config(&first, &second, "");
    let routes = plain();
    let entry = entry(&routes);
    let (_scratch, blobs) = blobs();
    for asked in [
        ask(None, Some("low")),
        ask(Some("a/m"), Some("max")),
        ask(Some("a/m"), Some("off")),
        ask(Some("b/n"), Some("max")),
        ask(Some("b/n"), Some("low")),
    ] {
        entry.call(&config, &blobs, asked).await.expect("答得上来");
    }
    assert_eq!(effort(&first, 0), "low", "有这一档，照它");
    assert_eq!(effort(&first, 1), "high", "没有这一档，照配置的默认");
    assert_eq!(effort(&first, 2), "none", "off：没有开关的发 none");
    assert_eq!(effort(&second, 0), "max", "有这一档，照它");
    assert_eq!(
        effort(&second, 1),
        Value::Null,
        "没有这一档、配置也没有：不带"
    );
}

#[tokio::test]
async fn every_member_of_a_pool_decides_for_itself() {
    let first = Server::start(hellos(1)).await;
    let second = Server::start(hellos(1)).await;
    let config = config(&first, &second, "");
    let routes = plain();
    let entry = entry(&routes);
    let (_scratch, blobs) = blobs();
    for _ in 0..2 {
        entry
            .call(&config, &blobs, ask(Some("@p"), Some("low")))
            .await
            .expect("答得上来");
    }
    assert_eq!(effort(&first, 0), "low", "a/m 有 low");
    assert_eq!(effort(&second, 0), Value::Null, "b/n 没有 low、也没有默认");
}

#[tokio::test]
async fn a_member_switched_to_after_an_error_decides_again() {
    let first = Server::start(hellos(1)).await;
    let second = Server::start(vec![limited()]).await;
    let config = config(&first, &second, "");
    let routes = plain();
    let (_scratch, blobs) = blobs();
    let answered = entry(&routes)
        .call(&config, &blobs, ask(Some("@q"), Some("max")))
        .await
        .expect("换到 a/m 答上来");
    assert_eq!(answered.model, "m");
    assert_eq!(effort(&second, 0), "max", "b/n 有 max");
    assert_eq!(effort(&first, 0), "high", "a/m 没有 max，照配置");
}

/// 照整理记忆的登记发一次，后备是 `a/m`，另定 `max`。
async fn organize(config: &TurnConfig) -> String {
    let routes = plain();
    let (_scratch, blobs) = blobs();
    let answer = entry(&routes)
        .call_side(
            config,
            &blobs,
            ask(None, Some("max")),
            &ORGANIZE,
            Some("a/m".to_string()),
        )
        .await
        .expect("答得上来");
    format!("{}/{}", answer.provider, answer.model)
}

#[tokio::test]
async fn a_side_request_judges_its_pool_member_and_its_fallback_each() {
    let first = Server::start(hellos(2)).await;
    let second = Server::start(hellos(1)).await;
    let answered = organize(&config(&first, &second, r#""b/n""#)).await;
    assert_eq!(answered, "b/n");
    assert_eq!(effort(&second, 0), "max", "池里的成员有 max");
    let answered = organize(&config(&first, &second, "")).await;
    assert_eq!(answered, "a/m", "池是空的，照后备");
    assert_eq!(effort(&first, 0), "high", "后备没有 max，照配置");

    let failing = Server::start(vec![Reply::error(500, &[], "boom"); 4]).await;
    let answered = organize(&config(&first, &failing, r#""b/n""#)).await;
    assert_eq!(answered, "a/m", "池里出错，退到后备");
    assert_eq!(effort(&failing, 0), "max", "先试的池里成员照它");
    assert_eq!(effort(&first, 1), "high", "退到的后备照配置");
}

/// 没定的：请求体和以前一个字节不差（只照配置的默认 `high`）。
#[tokio::test]
async fn without_an_effort_the_body_is_byte_for_byte_the_same() {
    let first = Server::start(hellos(1)).await;
    let second = Server::start(Vec::new()).await;
    let config = config(&first, &second, "");
    let routes = plain();
    let (_scratch, blobs) = blobs();
    entry(&routes)
        .call(&config, &blobs, ask(None, None))
        .await
        .expect("答得上来");
    let sent = String::from_utf8(first.received()[0].body.to_vec()).expect("UTF-8");
    assert_eq!(
        sent,
        r#"{"model":"m","messages":[{"role":"user","content":"hi"}],"stream":true,"stream_options":{"include_usage":true},"reasoning_effort":"high"}"#
    );
}
