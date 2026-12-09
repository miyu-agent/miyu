//! 边收边读的一次 GET（施工 LW-39，`http.md`「一次 GET」）：拉 models.dev 的目录。请求压缩（`Accept-Encoding: gzip`），
//! 回 `gzip` 的边收边解，不写的照原样；正文不攒成一整块，一块一块地交给阻塞线程里读的一方，读的一方读成什么交回什么。
//!
//! 和 [`crate::get()`] 一样有总时限、`ETag`、大小上限：收到的（压缩的）、解开的各数一遍，哪一个超了都算出错。别的写法
//! （`br`、`deflate` 这些，我们没要）不认。出错的原话同 [`crate::get()`]：英文的一句，不带地址。

use std::io::{self, Read};

use bytes::Bytes;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT_ENCODING, CONTENT_ENCODING, ETAG, HeaderMap, HeaderValue};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::get::{Get, chain, failure, headers_of};

/// 收到一块交一块，最多攒几块没被读走：读的一方慢的时候收的一方等着，内存里只有这几块。
const QUEUE: usize = 8;

/// 拿到了什么。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Streamed<T> {
    /// 2xx：读的一方读出来的，和回的 `ETag`（没有的没有）。
    Read {
        /// 读出来的。
        value: T,
        /// 回的 `ETag`。
        etag: Option<String>,
    },
    /// 304：和上次的一样。
    NotModified,
}

/// GET 一次，正文边收边交给 `read`（在阻塞线程里调，读的是解开了的字节）。
///
/// # Errors
///
/// 同 [`crate::get()`]；回的写法不认得（不是 `gzip` 也不是不写）、解压坏了、解开的超过上限，也是错。`read` 交回错的照它的
/// 原话；收的那一头先出了错（断了、超了上限）的照收的那一头的原话。
pub async fn get_streamed<T, F>(get: Get<'_>, read: F) -> Result<Streamed<T>, String>
where
    T: Send + 'static,
    F: FnOnce(&mut dyn Read) -> Result<T, String> + Send + 'static,
{
    let mut headers = headers_of(&get).map_err(|failed| failed.message)?;
    headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
    match timeout(get.timeout, exchange(get, headers, read)).await {
        Ok(got) => got,
        Err(_) => Err(format!(
            "timed out after {} seconds",
            get.timeout.as_secs_f64()
        )),
    }
}

/// 发、一边收一边交给阻塞线程里读的一方。
async fn exchange<T, F>(get: Get<'_>, headers: HeaderMap, read: F) -> Result<Streamed<T>, String>
where
    T: Send + 'static,
    F: FnOnce(&mut dyn Read) -> Result<T, String> + Send + 'static,
{
    let broken = |error: reqwest::Error| chain(&error.without_url());
    let mut response = get
        .client
        .get(get.url)
        .headers(headers)
        .send()
        .await
        .map_err(broken)?;
    let status = response.status();
    if status == StatusCode::NOT_MODIFIED {
        return Ok(Streamed::NotModified);
    }
    if !status.is_success() {
        return Err(failure(status, response).await.message);
    }
    let gzip = match response.headers().get(CONTENT_ENCODING) {
        None => false,
        Some(value) => match value.to_str().map(str::trim) {
            Ok(coding) if coding.eq_ignore_ascii_case("gzip") => true,
            Ok(coding) if coding.eq_ignore_ascii_case("identity") => false,
            _ => return Err("content encoding is not gzip".to_string()),
        },
    };
    let etag = response
        .headers()
        .get(ETAG)
        .and_then(|etag| etag.to_str().ok())
        .map(str::to_string);
    let (sender, receiver) = mpsc::channel(QUEUE);
    let limit = get.limit;
    let reading = tokio::task::spawn_blocking(move || {
        let body = Body {
            receiver,
            piece: Bytes::new(),
        };
        let mut body: Box<dyn Read> = if gzip {
            Box::new(flate2::read::GzDecoder::new(body))
        } else {
            Box::new(body)
        };
        let mut limited = Limited {
            inner: &mut body,
            left: limit,
            limit,
        };
        read(&mut limited)
    });
    // 收的一方：断了、超了上限的是原话；读的一方先停了（读完了、读坏了）的不算，照它交回的说。
    let mut received = 0usize;
    let cut = loop {
        let chunk = match response.chunk().await {
            Ok(Some(chunk)) => chunk,
            Ok(None) => {
                // 读的一方已经停了的收不到，无妨。
                let _stopped = sender.send(Message::End).await;
                break None;
            }
            Err(error) => break Some(broken(error)),
        };
        received += chunk.len();
        if received > limit {
            break Some(format!("body over {limit} bytes"));
        }
        if sender.send(Message::Piece(chunk)).await.is_err() {
            break None;
        }
    };
    if let Some(cut) = &cut {
        // 告诉读的一方这一趟断了，别当读完了。
        let _stopped = sender.send(Message::Cut(cut.clone())).await;
    }
    drop(sender);
    let value = reading.await.map_err(|error| {
        if error.is_panic() {
            "reading the body panicked".to_string()
        } else {
            "reading the body was cancelled".to_string()
        }
    })?;
    match cut {
        Some(cut) => Err(cut),
        None => value.map(|value| Streamed::Read { value, etag }),
    }
}

/// 收的一方交给读的一方的。
enum Message {
    /// 一块正文。
    Piece(Bytes),
    /// 收完了。
    End,
    /// 断了：原话。
    Cut(String),
}

/// 读的一方手里的正文：一块一块地从通道里取。收的一方没说「收完了」就没了的（时限到了、出了错）是截断，不当读完了。
struct Body {
    receiver: mpsc::Receiver<Message>,
    piece: Bytes,
}

impl Read for Body {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.piece.is_empty() {
            match self.receiver.blocking_recv() {
                Some(Message::Piece(piece)) => self.piece = piece,
                Some(Message::End) => return Ok(0),
                Some(Message::Cut(cut)) => return Err(io::Error::other(cut)),
                None => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "body cut short",
                    ));
                }
            }
        }
        let n = out.len().min(self.piece.len());
        out[..n].copy_from_slice(&self.piece[..n]);
        self.piece = self.piece.slice(n..);
        Ok(n)
    }
}

/// 解开的字节数到上限就出错：压得很小、解开很大的正文不让它一直解下去。
struct Limited<'a> {
    inner: &'a mut dyn Read,
    left: usize,
    limit: usize,
}

impl Read for Limited<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(out)?;
        if n > self.left {
            return Err(io::Error::other(format!(
                "body over {} bytes once decompressed",
                self.limit
            )));
        }
        self.left -= n;
        Ok(n)
    }
}
