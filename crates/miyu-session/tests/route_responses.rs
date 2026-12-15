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

/// 会话的请求真发给 Responses 时带的三样（施工 RCA-2）：请求体的 `prompt_cache_key`、请求头 `session-id`、`thread-id`，没有开关。
/// 期望的值照 [`responses_thread`] 算。
fn assert_identified(request: &miyu_http::testkit::Received, thread: &str) {
    let sent: serde_json::Value = serde_json::from_slice(&request.body).expect("JSON");
    assert_eq!(sent["prompt_cache_key"], thread, "{sent}");
    assert_eq!(request.header("session-id"), Some(thread));
    assert_eq!(request.header("thread-id"), Some(thread));
}

/// 什么都没带：没有会话的、别的驱动。
fn assert_anonymous(request: &miyu_http::testkit::Received) {
    let sent: serde_json::Value = serde_json::from_slice(&request.body).expect("JSON");
    assert!(sent.get("prompt_cache_key").is_none(), "{sent}");
    assert_eq!(request.header("session-id"), None);
    assert_eq!(request.header("thread-id"), None);
}

/// 不写任何配置，同一个会话的主请求和起标题的旁路请求都带同一个标识：照会话编号算、不是会话编号本身，不写文件。`User-Agent`
/// 照旧是 Miyu 自己的。
#[tokio::test]
async fn responses_session_ids_are_sent_without_any_setting() {
    use crate::support::Home;
    use crate::support::routing::{configs, turn};
    use miyu_models::headers::responses_thread;

    let server = Server::start(hellos(4)).await;
    let mut home = Home::new();
    home.configs = configs(&config(&server.base_url, ""), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let handle = home.create(&routes).await;
    turn(&handle, "cmd-1").await;
    turn(&handle, "cmd-2").await;
    let thread = responses_thread(handle.id().as_str());
    assert_ne!(thread, handle.id().as_str());
    let received = server.received();
    assert!(received.len() >= 3, "两轮主请求加起标题的");
    for request in &received {
        assert_identified(request, &thread);
        assert_eq!(request.header("user-agent"), Some(MIYU_UA));
        for name in ["session-id", "thread-id"] {
            let count = request
                .headers
                .iter()
                .filter(|(key, _)| key.eq_ignore_ascii_case(name))
                .count();
            assert_eq!(count, 1, "{name}");
        }
    }
    let dir = home.root.session_dir(handle.id());
    let names: Vec<String> = std::fs::read_dir(&dir)
        .expect("会话目录在")
        .map(|entry| {
            entry
                .expect("读得出")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(
        names.iter().all(|name| !name.contains("thread")),
        "{names:?}"
    );
}

/// 用户写了同名的头（不分大小写，连发送时才填的模板也算）的照用户的，不加第二条；请求体的缓存键照旧是算出来的值，不抄头的值。
#[tokio::test]
async fn responses_session_ids_leave_written_headers_alone() {
    use crate::support::Home;
    use crate::support::routing::{configs, turn};
    use miyu_models::headers::responses_thread;

    let server = Server::start(hellos(2)).await;
    let mut home = Home::new();
    let written = "headers = [\"sEssion-Id: mine\", \"THREAD-ID: t-{model}\"]";
    home.configs = configs(&config(&server.base_url, written), &key());
    let handle = home
        .create(&routes(json!({}), Duration::from_secs(60)))
        .await;
    turn(&handle, "cmd-1").await;
    let request = &server.received()[0];
    let thread = responses_thread(handle.id().as_str());
    assert_eq!(body(&server, 0)["prompt_cache_key"], thread.as_str());
    assert_eq!(request.header("session-id"), Some("mine"));
    assert_eq!(request.header("thread-id"), Some("t-m"));
    for name in ["session-id", "thread-id"] {
        let count = request
            .headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case(name))
            .count();
        assert_eq!(count, 1, "{name}");
    }
}

/// 一次性调用只有用途，不能把所有用途相同的请求当成同一个会话：什么都不带。
#[tokio::test]
async fn responses_session_ids_skip_one_shot_calls() {
    let server = Server::start(hellos(1)).await;
    let config = frozen(&config(&server.base_url, ""), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let (_scratch, blobs) = blobs();
    entry(&routes)
        .call(&config, &blobs, asking(None, "platform", "hi"))
        .await
        .expect("答得上来");
    assert_anonymous(&server.received()[0]);
}

/// 同一家供应商切到 Chat Completions 时，不发 Responses 的这三样。
#[tokio::test]
async fn responses_session_ids_do_not_affect_chat_completions() {
    use crate::support::Home;
    use crate::support::routing::{configs, turn};

    let server = Server::start(crate::support::routing::hellos(2)).await;
    let source = config(&server.base_url, "").replace("openai-responses", "openai-chat");
    let mut home = Home::new();
    home.configs = configs(&source, &key());
    let handle = home
        .create(&routes(json!({}), Duration::from_secs(60)))
        .await;
    turn(&handle, "cmd-1").await;
    assert_anonymous(&server.received()[0]);
}

/// 重启（载入）以后照旧是这个值；持久分叉沿用来源会话的标识（种子照来源，施工 FC-1），不换成分叉自己的编号。
#[tokio::test]
async fn responses_session_ids_survive_a_restart_and_carry_into_a_fork() {
    use crate::support::routing::{configs, turn};
    use crate::support::{Home, alice, id, now, stop};
    use miyu_models::headers::responses_thread;

    let server = Server::start(hellos(8)).await;
    let mut home = Home::new();
    home.configs = configs(&config(&server.base_url, ""), &key());
    let routes = routes(json!({}), Duration::from_secs(60));
    let handle = home.create(&routes).await;
    let original = responses_thread(handle.id().as_str());
    turn(&handle, "cmd-1").await;
    stop(&handle).await;
    let parent = home.load(handle.id(), &routes).await;
    let before = server.received().len();
    turn(&parent, "cmd-2").await;
    stop(&parent).await;
    let received = server.received();
    assert!(received.len() > before);
    for request in &received {
        assert_identified(request, &original);
    }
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
    let requests = server.received();
    assert!(requests.len() > received.len());
    assert_ne!(responses_thread(child.as_str()), original);
    for request in &requests[received.len()..] {
        assert_identified(request, &original);
    }
}

/// DeepSeek 联网搜索那条线（出厂档案里 `deepseek` 的 `search` 要的是 openai-responses）和别家一样带这三样：出厂档案里这一家
/// 没有关掉它的项。地址是回环的，搜索工具本身不声明（只认官方地址），这里守的是「换成 Responses 去问 DeepSeek」这一截。
#[tokio::test]
async fn responses_session_ids_are_sent_to_deepseek_as_well() {
    use crate::support::Home;
    use crate::support::routing::{configs, turn};
    use miyu_models::headers::responses_thread;

    let shipped: serde_json::Value =
        toml_edit::de::from_str(include_str!("../../../resources/models/profiles.toml"))
            .expect("出厂的档案读得进来");
    let deepseek = shipped["providers"]["deepseek"].clone();
    assert_eq!(deepseek["search"]["driver"], "openai-responses");
    let server = Server::start(hellos(2)).await;
    let source = format!(
        "[providers.deepseek]\ndriver = \"openai-responses\"\nbase_url = \"{}\"\nkey = {{ env = \"GPT_KEY\" }}\n\n[models]\nchat = \"deepseek/deepseek-flash\"\n",
        server.base_url
    );
    let mut home = Home::new();
    home.configs = configs(&source, &key());
    let routes = routes(
        json!({"providers": {"deepseek": deepseek}}),
        Duration::from_secs(60),
    );
    let handle = home.create(&routes).await;
    turn(&handle, "cmd-1").await;
    assert_identified(
        &server.received()[0],
        &responses_thread(handle.id().as_str()),
    );
}
