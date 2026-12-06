//! 读流不照安静多久判错（施工 TO-2，2026-12-07 项目主人定）：对方等响应头、读流时多久不出新的内容、只发保活注释，都
//! 接着等，之后来了内容照常收完；内容一直在来、比原来的总时限（等的基数的十倍）还长的，也照常收完。原来这几种都判成
//! 「空闲超时」（卡住）或者「总超时」，丢掉重来。只有说完以后只差 `[DONE]` 的那一截还是有限地等（施工 YC-8）。

use std::time::Duration;

use crate::support::{BODY, driver, sample};
use miyu_http::testkit::{Piece, Reply, Server};
use miyu_http::{Attempt, Endpoint, Outcome, Progress, Proxy, client, send};
use miyu_kernel::accumulate::Delta;

/// 等的基数：原来就是空闲时限，下面每一段安静都明显比它长。
const IDLE: Duration = Duration::from_millis(300);
/// 假服务器多久发一片。
const BEAT: Duration = Duration::from_millis(50);
/// 最多等多久：比下面最长的剧本宽得多。
const PATIENCE: Duration = Duration::from_secs(20);

/// 第 `n` 条事件（从 0 数）在样本里的起止。
fn event(stream: &[u8], n: usize) -> std::ops::Range<usize> {
    let mut start = 0;
    for index in 0..=n {
        let end = start
            + stream[start..]
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
                .unwrap_or_else(|| panic!("有第 {index} 条"))
            + 4;
        if index == n {
            return start..end;
        }
        start = end;
    }
    unreachable!()
}

/// 照剧本 `body` 回，等它收场；`PATIENCE` 内没收场的、出了错的照失败。交回解出来的正文，连起来。
async fn said(body: Vec<Piece>) -> String {
    let server = Server::start(vec![Reply::stream(body)]).await;
    let endpoint = Endpoint::new(&server.base_url, "sk-test");
    let client = client(Proxy::Off).expect("造得出客户端");
    let driver = driver();
    let mut text = String::new();
    let sent = send(
        Attempt {
            client: &client,
            endpoint: &endpoint,
            driver: &driver,
            body: BODY.to_vec().into(),
            path: "/chat/completions",
            idle: IDLE,
        },
        std::future::pending(),
        |step| {
            if let Progress::Delta(Delta::Text { text: piece, .. }) = step {
                text.push_str(&piece);
            }
        },
    );
    let outcome = tokio::time::timeout(PATIENCE, sent)
        .await
        .unwrap_or_else(|_| panic!("{PATIENCE:?} 内没有收场"));
    assert!(
        matches!(outcome, Outcome::Ended { error: None, .. }),
        "照常说完，不判卡住、不判超时：{outcome:?}"
    );
    text
}

/// 响应开了头以后只剩保活注释，发了比等的基数长得多的一阵（中转站攒着一整段工具调用时就是这样），之后接着来内容。
#[tokio::test]
async fn keep_alives_for_a_long_while_then_content_is_a_normal_reply() {
    let stream = sample("openai-text");
    let mut body = vec![Piece::Bytes(stream[event(&stream, 0)].to_vec())];
    for _ in 0..30 {
        body.push(Piece::Wait(BEAT));
        body.push(Piece::Bytes(b": keep-alive\r\n\r\n".to_vec()));
    }
    body.push(Piece::Bytes(stream[event(&stream, 0).end..].to_vec()));
    assert_eq!(said(body).await, "你好！");
}

/// 响应开了头以后一个字节都不发，比等的基数长得多，之后接着来内容。
#[tokio::test]
async fn a_long_silence_mid_reply_is_a_normal_reply() {
    let stream = sample("openai-text");
    let body = vec![
        Piece::Bytes(stream[..event(&stream, 1).end].to_vec()),
        Piece::Wait(IDLE * 5),
        Piece::Bytes(stream[event(&stream, 1).end..].to_vec()),
    ];
    assert_eq!(said(body).await, "你好！");
}

/// 收完请求以后压着响应头不回，比等的基数长得多（模型想很久才开口的那种）。
#[tokio::test]
async fn a_long_wait_for_the_headers_is_a_normal_reply() {
    let body = vec![
        Piece::HoldHead(IDLE * 5),
        Piece::Bytes(sample("openai-text")),
    ];
    assert_eq!(said(body).await, "你好！");
}

/// 内容一直在来，加起来比原来的总时限（等的基数的十倍）还长：照常收完，不再有总时限。
#[tokio::test]
async fn a_reply_longer_than_the_old_total_limit_is_a_normal_reply() {
    let stream = sample("openai-text");
    let hello = stream[event(&stream, 1)].to_vec();
    let mut body = vec![Piece::Bytes(stream[event(&stream, 0)].to_vec())];
    let times = 80;
    for _ in 0..times {
        body.push(Piece::Wait(BEAT));
        body.push(Piece::Bytes(hello.clone()));
    }
    body.push(Piece::Bytes(stream[event(&stream, 2).start..].to_vec()));
    let started = std::time::Instant::now();
    let text = said(body).await;
    assert!(
        started.elapsed() > IDLE * 10,
        "剧本比原来的总时限长：{:?}",
        started.elapsed()
    );
    assert_eq!(text, format!("{}！", "你好".repeat(times)));
}

/// 收到 `finish_reason`、只差 `[DONE]` 就停住的，只再等一小截（等的基数的十分之一，最多 10 秒）就当说完了收尾（施工 YC-8，
/// 压测 O12）。原来等满空闲超时：回复早显示完了，会话还「忙」3 分钟。
#[tokio::test]
async fn a_finished_reply_does_not_wait_long_for_its_end() {
    let stream = sample("openai-text");
    let done = stream
        .windows(12)
        .position(|window| window == b"data: [DONE]")
        .expect("有 [DONE]");
    let server = Server::start(vec![Reply::stream(vec![
        Piece::Bytes(stream[..done].to_vec()),
        Piece::Stall,
    ])])
    .await;
    let endpoint = Endpoint::new(&server.base_url, "sk-test");
    let client = client(Proxy::Off).expect("造得出客户端");
    let driver = driver();
    let idle = Duration::from_secs(3);
    let started = std::time::Instant::now();
    let outcome = send(
        Attempt {
            client: &client,
            endpoint: &endpoint,
            driver: &driver,
            body: BODY.to_vec().into(),
            path: "/chat/completions",
            idle,
        },
        std::future::pending(),
        |_| {},
    )
    .await;
    let took = started.elapsed();
    assert!(
        matches!(outcome, Outcome::Ended { error: None, .. }),
        "{outcome:?}"
    );
    assert!(
        took < Duration::from_secs(2),
        "等了 {took:?}，不该等满 {idle:?}"
    );
}
