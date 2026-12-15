//! 路由接上 OpenAI 的 Responses 接口（`internal/blueprint/drivers/openai-responses.md`、`models.md`「驱动要守的约定」第 2、11、13
//! 条，施工 8-13）：驱动照供应商的 `driver` 造，发到 `/responses`，带 `Bearer`；输出上限照旧不替它填；思考强度照这一家的写法，
//! 有思考档位的模型没配强度也要加密的思考（施工 ME-2）；
//! 回来的流照这一家解。
//!
//! 假服务器在本机回环上，档案是空的、没有目录：资料全照手写的。

use std::time::Duration;

use crate::support::calling::{asking, bearer, blobs, body, entry, frozen};
use crate::support::routing::routes;
use miyu_config::secret::Reference;
use miyu_http::testkit::{Piece, Reply, Server};
use miyu_kernel::event::Usage;
use miyu_session::Answer;
use serde_json::json;

/// Responses 说「你好！」的流，`n` 份。
fn hellos(n: usize) -> Vec<Reply> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../internal/designs/samples/drivers/openai-responses/streams/text.sse");
    let bytes = std::fs::read(&path).expect("样本读得到");
    (0..n)
        .map(|_| Reply::stream(vec![Piece::Bytes(bytes.clone())]))
        .collect()
}

/// 一家 `gpt` 在 `base_url`，驱动 `openai-responses`，key 是 `{ env = "GPT_KEY" }`；`models.chat` 是 `gpt/m`。`models` 接在后面。
fn config(base_url: &str, models: &str) -> String {
    format!(
        "[providers.gpt]\ndriver = \"openai-responses\"\nbase_url = \"{base_url}\"\nkey = {{ env = \"GPT_KEY\" }}\n\n{models}\n[models]\nchat = \"gpt/m\"\n"
    )
}

fn key() -> Vec<(Reference, &'static str)> {
    vec![(Reference::Env("GPT_KEY".to_string()), "sk-test")]
}

#[tokio::test]
async fn a_call_goes_to_responses_with_a_bearer_and_is_decoded() {
    let server = Server::start(hellos(2)).await;
    let models = "[providers.gpt.models.m]\nmax_output = 32000\n";
    let config = frozen(&config(&server.base_url, models), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    let entry = entry(&routes);
    let answered = entry
        .call(&config, &blobs, asking(None, "platform", "hi"))
        .await;
    assert_eq!(
        answered,
        Ok(Answer {
            text: "你好！".to_string(),
            provider: "gpt".to_string(),
            model: "m".to_string(),
            usage: Some(Usage {
                uncached: 80,
                cache_read: 1920,
                cache_write: 0,
                output: 3,
                reasoning: None,
                context: None,
            }),
        })
    );
    let received = &server.received()[0];
    assert!(received.path.ends_with("/responses"), "{}", received.path);
    assert_eq!(bearer(&server, 0).as_deref(), Some("Bearer sk-test"));
    let sent = body(&server, 0);
    assert_eq!(sent["store"], false);
    assert_eq!(sent["input"], json!([{"role": "user", "content": "hi"}]));
    assert!(
        sent.get("max_output_tokens").is_none(),
        "资料有最大输出也不替它填"
    );
    let mut limited = asking(None, "platform", "hi");
    limited.max_tokens = Some(100);
    let _answered = entry.call(&config, &blobs, limited).await;
    assert_eq!(body(&server, 1)["max_output_tokens"], 100, "写了的照它");
}

#[tokio::test]
async fn the_configured_effort_is_written_the_responses_way() {
    let server = Server::start(hellos(1)).await;
    let models =
        "[providers.gpt.models.m]\nreasoning = [\"off\", \"low\", \"high\"]\neffort = \"low\"\n";
    let config = frozen(&config(&server.base_url, models), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    let _answered = entry(&routes)
        .call(&config, &blobs, asking(None, "platform", "hi"))
        .await;
    let sent = body(&server, 0);
    assert_eq!(
        sent["reasoning"],
        json!({"effort": "low", "summary": "auto"})
    );
    assert_eq!(sent["include"], json!(["reasoning.encrypted_content"]));
    assert!(sent.get("reasoning_effort").is_none());
}

/// 目录（这里是手写的资料）有思考档位的模型，没配强度也要加密的思考（施工 ME-2）：只发 `include`，不发 `reasoning`；没有档位的
/// 什么都不加。
#[tokio::test]
async fn a_thinking_model_asks_for_the_encrypted_thinking_without_an_effort() {
    let server = Server::start(hellos(2)).await;
    let models = "[providers.gpt.models.m]\nreasoning = [\"low\", \"high\"]\n\n[providers.gpt.models.plain]\nmax_output = 100\n";
    let config = frozen(&config(&server.base_url, models), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    let entry = entry(&routes);
    let _answered = entry
        .call(&config, &blobs, asking(None, "platform", "hi"))
        .await;
    let sent = body(&server, 0);
    assert_eq!(sent["include"], json!(["reasoning.encrypted_content"]));
    assert!(sent.get("reasoning").is_none(), "{sent}");
    let _answered = entry
        .call(&config, &blobs, asking(Some("gpt/plain"), "platform", "hi"))
        .await;
    let sent = body(&server, 1);
    assert!(sent.get("include").is_none(), "{sent}");
    assert!(sent.get("reasoning").is_none(), "{sent}");
}

const MIYU_UA: &str = concat!("miyu/", env!("CARGO_PKG_VERSION"));

/// 同一个会话的主请求和起标题的请求使用独立于本机会话编号的同一个 UUIDv7，不把手写的头复制进请求体。
#[tokio::test]
async fn responses_affinity_follows_the_session_and_respects_explicit_headers() {
    use crate::support::Home;
    use crate::support::routing::{configs, turn};

    let routes = routes(json!({}), Duration::from_secs(60));
    let version = include_str!("../../../resources/models/codex-cli-version.txt").trim();
    let os = miyu_store::env::os_name().replace(|c: char| !matches!(c, ' '..='~'), "_");
    let ua = format!(
        "codex-tui/{version} ({os}; {}) unknown (codex-tui; {version})",
        std::env::consts::ARCH
    );
    for (settings, enabled, custom, expected_ua) in [
        ("", false, false, MIYU_UA),
        ("session_affinity = true", true, false, &ua),
        (
            "session_affinity = true\nheaders = [\"sEssion-Id: mine\", \"uSer-AGent: explicit/{model}\"]",
            true,
            true,
            "explicit/m",
        ),
    ] {
        let server = Server::start(hellos(4)).await;
        let mut home = Home::new();
        home.configs = configs(&config(&server.base_url, settings), &key());
        let handle = home.create(&routes).await;
        let file = home
            .root
            .session_dir(handle.id())
            .join("responses-thread-id");
        assert!(!file.exists());
        turn(&handle, "cmd-1").await;
        turn(&handle, "cmd-2").await;
        let received = server.received();
        assert!(received.len() >= 2);
        let expected = received[0].header("thread-id");
        assert_eq!(expected.is_some(), enabled);
        if let Some(key) = expected {
            let id = uuid::Uuid::parse_str(key).expect("UUID");
            assert_eq!(id.get_version_num(), 7);
            assert_eq!(id.to_string(), key);
            assert_ne!(key, handle.id().as_str());
            assert_eq!(std::fs::read_to_string(file).expect("已保存"), key);
        } else {
            assert!(!file.exists());
        }
        for request in &received {
            assert_eq!(request.header("user-agent"), Some(expected_ua));
            assert_eq!(request.header("originator"), None);
            assert_eq!(
                request
                    .headers
                    .iter()
                    .filter(|(name, _)| name.eq_ignore_ascii_case("user-agent"))
                    .count(),
                1
            );
            let sent: serde_json::Value = serde_json::from_slice(&request.body).expect("JSON");
            assert_eq!(
                sent.get("prompt_cache_key"),
                expected.map(|key| json!(key)).as_ref()
            );
            assert_eq!(request.header("thread-id"), expected);
            assert_eq!(
                request.header("session-id"),
                if custom { Some("mine") } else { expected }
            );
            assert_eq!(
                request
                    .headers
                    .iter()
                    .filter(|(name, _)| name.eq_ignore_ascii_case("session-id"))
                    .count(),
                usize::from(enabled)
            );
        }
    }
}

/// 一次性调用只有用途，不能把所有用途相同的请求当成同一个会话。
#[tokio::test]
async fn responses_affinity_skips_one_shot_calls() {
    let server = Server::start(hellos(1)).await;
    let config = frozen(&config(&server.base_url, "session_affinity = true"), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    entry(&routes)
        .call(&config, &blobs, asking(None, "platform", "hi"))
        .await
        .expect("答得上来");
    assert!(body(&server, 0).get("prompt_cache_key").is_none());
    assert_eq!(server.received()[0].header("session-id"), None);
    assert_eq!(server.received()[0].header("thread-id"), None);
    assert_eq!(server.received()[0].header("user-agent"), Some(MIYU_UA));
}

/// 同一家供应商切到其他协议时，不自动发送 Responses 的字段。
#[tokio::test]
async fn responses_affinity_does_not_affect_chat_completions() {
    use crate::support::Home;
    use crate::support::routing::{configs, turn};

    let server = Server::start(crate::support::routing::hellos(2)).await;
    let source = config(&server.base_url, "session_affinity = true")
        .replace("openai-responses", "openai-chat");
    let mut home = Home::new();
    home.configs = configs(&source, &key());
    let handle = home
        .create(&routes(json!({}), Duration::from_secs(60)))
        .await;
    turn(&handle, "cmd-1").await;
    assert!(body(&server, 0).get("prompt_cache_key").is_none());
    assert_eq!(server.received()[0].header("session-id"), None);
    assert_eq!(server.received()[0].header("thread-id"), None);
    assert_eq!(server.received()[0].header("user-agent"), Some(MIYU_UA));
}

/// 载入时读回原来的线程，持久分叉是独立的线程，不借用父会话的编号。
#[tokio::test]
async fn responses_affinity_resumes_a_thread_but_not_in_a_fork() {
    use crate::support::routing::{configs, turn};
    use crate::support::{Home, alice, id, now, stop};

    let server = Server::start(hellos(8)).await;
    let mut home = Home::new();
    home.configs = configs(&config(&server.base_url, "session_affinity = true"), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let handle = home.create(&routes).await;
    turn(&handle, "cmd-1").await;
    stop(&handle).await;
    let parent = home.load(handle.id(), &routes).await;
    let before = server.received().len();
    turn(&parent, "cmd-2").await;
    stop(&parent).await;
    let received = server.received();
    assert!(received.len() > before);
    let original = received[0].header("thread-id").expect("有线程编号");
    assert_eq!(received[before].header("thread-id"), Some(original));
    let child = miyu_session::new_id(now());
    miyu_session::fork(miyu_session::Fork {
        root: &home.root,
        parent: parent.id(),
        id: child.clone(),
        cause: id("f1"),
        by: alice(),
        at: now(),
        index: None,
        seal_after: None,
        within: None,
    })
    .await
    .expect("分叉得了");
    let fork = home.load(&child, &routes).await;
    turn(&fork, "cmd-3").await;
    let index = received.len();
    let requests = server.received();
    let thread = requests[index]
        .header("thread-id")
        .expect("分叉有自己的线程");
    assert_ne!(thread, original);
    assert_ne!(thread, child.as_str());
    assert_eq!(requests[index].header("session-id"), Some(thread));
    assert_eq!(body(&server, index)["prompt_cache_key"], thread);
}

/// 不能把磁盘上的任意文本带进请求，也不能在读不出编号时退回到本机会话编号。
#[tokio::test]
async fn responses_affinity_ignores_an_invalid_file() {
    use crate::support::Home;
    use crate::support::routing::{configs, turn};

    let server = Server::start(hellos(2)).await;
    let mut home = Home::new();
    home.configs = configs(&config(&server.base_url, "session_affinity = true"), &key());
    let handle = home
        .create(&routes(json!({}), Duration::from_secs(60)))
        .await;
    let file = home
        .root
        .session_dir(handle.id())
        .join("responses-thread-id");
    let invalid = "00000000-0000-4000-8000-000000000000";
    std::fs::write(&file, invalid).expect("写得进");
    turn(&handle, "cmd-1").await;
    assert_eq!(std::fs::read_to_string(file).expect("读得出"), invalid);
    assert!(body(&server, 0).get("prompt_cache_key").is_none());
    assert_eq!(server.received()[0].header("session-id"), None);
    assert_eq!(server.received()[0].header("thread-id"), None);
    assert_eq!(server.received()[0].header("user-agent"), Some(MIYU_UA));
}
