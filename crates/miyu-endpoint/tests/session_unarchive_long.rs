//! 很长的存档转成能接着聊的以后，第一句说得出去（施工 ARC-1，`internal/blueprint/compaction.md` 第三条第 10 条）：真核心走一遍。
//!
//! 一个数据根里用没有窗口的模型聊出一份日志，导进另一个数据根当存档，那里的模型窗口小，日志是窗口的五倍以上；转了以后说一句：
//! 先压缩，摘要请求也放不下，截短以后放得下，压完这一轮照常答完。假模型照请求的大小数 token，放不下的报 `context_too_long`：
//! 说超了多少的、不说的各走一遍，数得比本地估算多的、少的也各走一遍。

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::json;

use miyu_kernel::accumulate::{Delta, Kind};
use miyu_kernel::event::{Body, CallError, EndReason, ErrorClass, Purpose, Usage};
use miyu_kernel::id::{ModelName, ProviderId, Seq};
use miyu_kernel::origin::Model;
use miyu_kernel::request::Request;
use miyu_kernel::session::Limits;
use miyu_session::{Cancel, ForSession, ModelPort, Models, Reports, TurnConfig};
use miyu_tool::Catalog;

use crate::support::*;

/// 模型的窗口。
const WINDOW: u64 = 40_000;

/// 摘要指令里的一句：认得出哪一次是摘要请求。
const SUMMARIZE: &str = "Write a detailed summary of the conversation above";

/// 一次请求：是不是摘要请求、照这个模型数有多少 token、放不放得下。
#[derive(Debug, Clone, Copy)]
struct Asked {
    summary: bool,
    tokens: u64,
    fits: bool,
}

/// 照请求的大小数 token 的假模型：有窗口的，放不下就报 `context_too_long`，放得下答一句、报真的用量。
#[derive(Clone)]
struct Sized {
    window: Option<u64>,
    /// 一千个 token 有几个字节：本地估算是 4000。
    per_thousand: u64,
    /// 放不下的时候说不说超了多少。
    tells: bool,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl Sized {
    fn new(window: Option<u64>, per_thousand: u64, tells: bool) -> Sized {
        Sized {
            window,
            per_thousand,
            tells,
            asked: Arc::default(),
        }
    }

    fn asked(&self) -> Vec<Asked> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Models for Sized {
    fn port(&self, _: ForSession) -> Arc<dyn ModelPort> {
        Arc::new(self.clone())
    }
}

impl ModelPort for Sized {
    fn model(&self) -> Model {
        Model {
            endpoint: ProviderId::parse("deepseek").expect("端点合写法"),
            model: ModelName::parse("deepseek-v4").expect("模型名合写法"),
        }
    }

    fn limits(&self) -> Limits {
        Limits {
            model: self.model(),
            window: self.window,
            max_output: None,
            images: None,
            blind: false,
            identity: None,
        }
    }

    fn call(&self, _: Seq, request: Request, _: &TurnConfig, reports: Reports, _: Cancel) {
        if reports.purpose() == Some(&Purpose::Title) {
            return;
        }
        let bytes = request.canonical_bytes();
        let summary = String::from_utf8_lossy(&bytes).contains(SUMMARIZE);
        let tokens = bytes.len() as u64 * 1000 / self.per_thousand;
        let over = self
            .window
            .and_then(|window| tokens.checked_sub(window))
            .filter(|over| *over > 0);
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Asked {
                summary,
                tokens,
                fits: over.is_none(),
            });
        reports.sent(self.model(), request.hash());
        if let Some(over) = over {
            let error = CallError {
                class: ErrorClass::ContextTooLong,
                message: "HTTP 400: prompt is too long".to_string(),
                status: Some(400),
                retry_after_ms: None,
            };
            reports.ended(None, Some(error), None, self.tells.then_some(over));
            return;
        }
        let text = match summary {
            true => "<summary>前面聊了很多段。</summary>",
            false => "接上了。",
        };
        for delta in [
            Delta::Start {
                index: 0,
                kind: Kind::Text,
            },
            Delta::Text {
                index: 0,
                text: text.to_string(),
            },
            Delta::End { index: 0 },
        ] {
            reports.delta(delta);
        }
        let usage = Usage {
            uncached: tokens,
            cache_read: 0,
            cache_write: 0,
            output: 10,
            reasoning: None,
            context: None,
        };
        reports.ended(Some(usage), None, None, None);
    }
}

/// 第 `n` 句：八千多个字节，中文、代码各一半。
fn long(n: usize) -> String {
    let piece = format!(
        "第 {n} 段：把这个函数改成流式的，读到一行就处理一行。fn read_line(reader: &mut impl BufRead) -> io::Result<String>;\n"
    );
    piece.repeat(8_400 / piece.len())
}

/// 用没有窗口的模型聊 `turns` 轮长的，导出，交回会话编号和包的位置。
async fn exported(home: &Home, turns: usize) -> (String, std::path::PathBuf) {
    let model = Sized::new(None, 4000, false);
    let mut client =
        Client::connect(home.core_with_models(Arc::new(model.clone()), Catalog::default()));
    client.hello().await;
    let session = client.create("c1", "~").await;
    for n in 1..=turns {
        client.say(&format!("s{n}"), &session, &long(n)).await;
        home.until_turns(&session, n).await;
    }
    let last = model.asked().last().map_or(0, |asked| asked.tokens);
    assert!(last >= 5 * WINDOW, "日志是窗口的五倍以上：{last}");
    let out = home.work.join("long.zip");
    let reply = client
        .call(
            "e1",
            "session.export",
            json!({"session": session, "format": "bundle", "to": {"path": out}}),
        )
        .await;
    assert!(reply.get("error").is_none(), "{reply}");
    (session, out)
}

#[tokio::test]
async fn the_first_words_after_converting_a_very_long_archive_get_an_answer() {
    let source = Home::new();
    let (session, bundle) = exported(&source, 100).await;
    for (tells, per_thousand) in [
        (true, 3000),
        (true, 4000),
        (true, 5000),
        (false, 3000),
        (false, 4000),
        (false, 5000),
    ] {
        let what = format!("说超了多少：{tells}，一千个 token {per_thousand} 个字节");
        let home = Home::new();
        let model = Sized::new(Some(WINDOW), per_thousand, tells);
        let mut client =
            Client::connect(home.core_with_models(Arc::new(model.clone()), Catalog::default()));
        client.hello().await;
        let reply = client
            .call(
                "i1",
                "session.import",
                json!({"path": bundle, "archive": true}),
            )
            .await;
        assert_eq!(reply["result"]["sessions"], json!([session]), "{reply}");
        let reply = client
            .call("u1", "session.unarchive", json!({"session": session}))
            .await;
        assert_eq!(reply["result"], json!({}), "{reply}");
        let reply = client.say("after-1", &session, "接着上次的说").await;
        assert!(reply.get("error").is_none(), "{reply}");
        home.until_turns(&session, 101).await;
        let asked = model.asked();
        let ended = home
            .log(&session)
            .iter()
            .rev()
            .find_map(|event| match &event.body {
                Body::TurnEnded(ended) => Some(ended.reason.clone()),
                _ => None,
            });
        assert_eq!(ended, Some(EndReason::Completed), "{what}：{asked:?}");
        // 整份的摘要请求放不下，截一次就放得下，再发这一轮的主请求。
        let shape: Vec<_> = asked.iter().map(|one| (one.summary, one.fits)).collect();
        assert_eq!(
            shape,
            [(true, false), (true, true), (false, true)],
            "{what}：{asked:?}"
        );
        // 截得不多：留下的还有窗口的四分之一以上进了摘要。
        assert!(asked[1].tokens >= WINDOW / 4, "{what}：{asked:?}");
    }
}
