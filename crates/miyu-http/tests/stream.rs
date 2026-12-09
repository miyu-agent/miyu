//! 边收边读的一次 GET（施工 LW-39）：请求压缩、`gzip` 的边收边解、不写的照原样；正文没收完就开始读；304、`ETag`；压缩的、
//! 解开的各有上限；认不得的写法、坏的压缩、半路断了、不是 2xx、超时都是错，原话里没有地址。

use std::io::Write;
use std::time::{Duration, Instant};

use miyu_http::testkit::{Piece, Reply, Server};
use miyu_http::{Get, Proxy, Streamed, fetcher, get_streamed};

/// 读完的正文，连同读到第一个字节时过了多久（从发请求算起）。
type Took = (Vec<u8>, Duration);

/// 照 `server` 的地址加 `/api.json` GET 一次，读的一方把正文读完。
async fn fetch(
    server: &Server,
    etag: Option<&str>,
    limit: usize,
    timeout: Duration,
) -> Result<Streamed<Took>, String> {
    let client = fetcher(Proxy::Off).expect("造得出客户端");
    let url = format!("{}/api.json?key=sk-in-url", server.base_url);
    let started = Instant::now();
    get_streamed(
        Get {
            client: &client,
            url: &url,
            headers: &[],
            etag,
            timeout,
            limit,
        },
        move |body| {
            let mut first = [0u8; 1];
            let mut bytes = Vec::new();
            if body.read(&mut first).map_err(|error| error.to_string())? == 1 {
                bytes.push(first[0]);
            }
            let at = started.elapsed();
            body.read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            Ok((bytes, at))
        },
    )
    .await
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(bytes).expect("压得了");
    encoder.finish().expect("压得了")
}

fn reply(headers: &[(&str, &str)], body: Vec<Piece>) -> Reply {
    Reply {
        status: 200,
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
            .collect(),
        body,
    }
}

/// 一段够长的正文：压了以后也分得成两半。
fn text() -> Vec<u8> {
    (0..20_000)
        .map(|n| format!("{{\"model-{n}\": {}}}\n", n * 7))
        .collect::<String>()
        .into_bytes()
}

#[tokio::test]
async fn a_gzip_body_is_asked_for_and_read_as_it_arrives() {
    let text = text();
    let packed = gzip(&text);
    let (head, tail) = packed.split_at(packed.len() / 2);
    let server = Server::start(vec![reply(
        &[("Content-Encoding", "gzip"), ("ETag", "W/\"v2\"")],
        vec![
            Piece::Bytes(head.to_vec()),
            Piece::Wait(Duration::from_millis(600)),
            Piece::Bytes(tail.to_vec()),
        ],
    )])
    .await;
    let got = fetch(&server, Some("\"v1\""), 1 << 20, Duration::from_secs(10)).await;
    let Ok(Streamed::Read {
        value: (bytes, first),
        etag,
    }) = got
    else {
        panic!("读得到：{got:?}");
    };
    assert!(bytes == text, "解开的一字不差");
    assert_eq!(etag.as_deref(), Some("W/\"v2\""));
    assert!(
        first < Duration::from_millis(500),
        "后一半还没到就开始读了：{first:?}"
    );
    let received = server.received();
    assert_eq!(received[0].header("accept-encoding"), Some("gzip"));
    assert_eq!(received[0].header("if-none-match"), Some("\"v1\""));
}

#[tokio::test]
async fn a_plain_body_is_read_as_is_and_304_is_not_modified() {
    let server = Server::start(vec![
        reply(&[("ETag", "\"v1\"")], vec![Piece::Bytes(b"{}".to_vec())]),
        reply(
            &[("Content-Encoding", "identity")],
            vec![Piece::Bytes(b"[]".to_vec())],
        ),
        Reply::error(304, &[], ""),
    ])
    .await;
    let read = |got: Result<Streamed<Took>, String>| match got {
        Ok(Streamed::Read { value, etag }) => (value.0, etag),
        other => panic!("读得到：{other:?}"),
    };
    let long = Duration::from_secs(10);
    assert_eq!(
        read(fetch(&server, None, 64, long).await),
        (b"{}".to_vec(), Some("\"v1\"".to_string()))
    );
    assert_eq!(read(fetch(&server, None, 64, long).await).0, b"[]");
    assert_eq!(
        fetch(&server, Some("\"v1\""), 64, long).await,
        Ok(Streamed::NotModified)
    );
    assert_eq!(server.received()[0].header("if-none-match"), None);
}

#[tokio::test]
async fn limits_odd_encodings_and_broken_bodies_are_errors() {
    let text = text();
    let zeros = gzip(&vec![b' '; 4 << 20]);
    let bad = {
        let mut packed = gzip(&text);
        let at = packed.len() / 2;
        packed[at] ^= 0xff;
        packed
    };
    let mut server = Server::start(vec![
        reply(&[], vec![Piece::Bytes(text.clone())]),
        reply(&[("Content-Encoding", "gzip")], vec![Piece::Bytes(zeros)]),
        reply(
            &[("Content-Encoding", "br")],
            vec![Piece::Bytes(text.clone())],
        ),
        reply(&[("Content-Encoding", "gzip")], vec![Piece::Bytes(bad)]),
        reply(
            &[("Content-Encoding", "gzip")],
            vec![Piece::Bytes(gzip(&text)[..100].to_vec()), Piece::Drop],
        ),
        Reply::error(503, &[], "busy"),
        reply(&[], vec![Piece::Bytes(b"{".to_vec()), Piece::Stall]),
    ])
    .await;
    let long = Duration::from_secs(10);
    let error = |got: Result<Streamed<Took>, String>| got.expect_err("是错");
    assert_eq!(
        error(fetch(&server, None, 1000, long).await),
        "body over 1000 bytes",
        "收到的超了上限"
    );
    let over = error(fetch(&server, None, 1 << 20, long).await);
    assert!(over.contains("once decompressed"), "解开的超了上限：{over}");
    assert_eq!(
        error(fetch(&server, None, 1 << 20, long).await),
        "content encoding is not gzip"
    );
    let corrupt = error(fetch(&server, None, 1 << 20, long).await);
    assert!(!corrupt.is_empty(), "坏的压缩");
    let cut = error(fetch(&server, None, 1 << 20, long).await);
    assert!(!cut.is_empty(), "半路断了");
    assert_eq!(error(fetch(&server, None, 64, long).await), "HTTP 503");
    let started = Instant::now();
    assert_eq!(
        error(fetch(&server, None, 64, Duration::from_millis(300)).await),
        "timed out after 0.3 seconds"
    );
    assert!(started.elapsed() < Duration::from_secs(5), "到点就停");
    server.wait_closed(7).await;
    for problem in [over, corrupt, cut] {
        assert!(!problem.contains("sk-in-url"), "原话里没有地址：{problem}");
    }
}
