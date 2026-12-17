//! 发请求时把 blob 没了的图片、文件换成一句话（施工 BL-1，`internal/blueprint/session/actor.md`「8. 经路由请求」第 8 款）。
//!
//! 历史只追加：一个图片、文件块引用的 blob 存处里没有了（断电后只剩引用、人删了数据根里的文件），编码报缺了哪一个、什么都
//! 不发，这个会话以后每一次请求都一样失败。在这里先问存处请求引用的每一个 blob 在不在（[`Blobs::exists`]）：
//!
//! - 不在的那一块换成一块字（[`miyu_drivers::replace_missing`]），照常发，记一行 `WARN missing blob replaced`；
//! - 在的、问出错的（权限、I/O）不换：照旧去取，取不出来的由编码报错。读不了的可能只是一时的，悄悄瞒着模型不对；
//! - 一个图片、文件都没有的请求（多数请求）、占位里没有那两句的（一次性入口；以前造的会话造会话、载入时已经补上了资源目录里的，`snapshot::driver_texts`）不问、不跳阻塞线程，原样借着。

use std::borrow::Cow;
use std::collections::BTreeSet;

use miyu_drivers::{DriverTexts, referenced, replace_missing};
use miyu_kernel::id::ContentHash;
use miyu_kernel::request::Request;
use miyu_store::blob::Blobs;

use crate::TARGET;
use crate::blocking::blocking;

/// 请求 `request` 里 blob 没了的图片、文件换成 `texts` 里的那一句，交回换过的；一块都没换的原样交回。
pub(super) async fn replaced<'a>(
    request: Cow<'a, Request>,
    texts: &DriverTexts,
    blobs: &Blobs,
) -> Cow<'a, Request> {
    if !texts.knows_missing() {
        return request;
    }
    let asked = referenced(&request);
    if asked.is_empty() {
        return request;
    }
    let blobs = blobs.clone();
    let gone = blocking(move || gone(&blobs, asked)).await;
    let Some(first) = gone.first() else {
        return request;
    };
    tracing::warn!(target: TARGET, blob = %first, count = gone.len(), "missing blob replaced");
    let mut request = request.into_owned();
    replace_missing(&mut request, &gone, texts);
    Cow::Owned(request)
}

/// `asked` 里存处说不在的那几个。问出错的不算：照旧去取。碰磁盘，在阻塞线程里调。
fn gone(blobs: &Blobs, asked: BTreeSet<ContentHash>) -> BTreeSet<ContentHash> {
    asked
        .into_iter()
        .filter(|hash| matches!(blobs.exists(hash), Ok(false)))
        .collect()
}
