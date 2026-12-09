//! 量尺（施工 LW-39）：后台更新拉一次真目录、拉完以后第一次读、第二次读各要多久，缓存目录里留下多少字节。假服务器在本机
//! 回环上发安装包带的那一份快照，不连外网，量的是这台机器上的活，不算网速。
//!
//! 施工 LW-39 以前只有不压缩的那几轮（请求不带 `Accept-Encoding`）。
//!
//! `cargo test --release -p miyu-core --test all -- --ignored --nocapture catalog_measure`。只断言拉得到、读得出，不断言耗时。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use miyu_core::models::catalog::{Places, load};
use miyu_core::models::refresh::{Refreshed, Refresher};
use miyu_http::testkit::{Piece, Reply, Server};
use miyu_http::{Proxy, fetcher};
use miyu_models::matching::Vendors;
use miyu_models::profile::Profiles;
use miyu_session::{ModelData, Observed};

/// 安装包带的快照所在的目录。
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/models")
}

/// 目录里每个文件多大，连同合计。
fn sizes(dir: &Path) -> (Vec<(String, u64)>, u64) {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    let len = entry.metadata().ok()?.len();
                    Some((entry.file_name().to_string_lossy().into_owned(), len))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let total = files.iter().map(|(_, len)| len).sum();
    (files, total)
}

/// 拉一次、读两次，印出耗时和缓存目录里的字节。`reply` 是假服务器回的那一份。
async fn round(label: &str, reply: Reply) {
    let dir = std::env::temp_dir().join(format!(
        "miyu-catalog-measure-{}-{label}",
        std::process::id()
    ));
    let cache = dir.join("cache");
    std::fs::create_dir_all(&cache).expect("建得了");
    let data = ModelData::new(Profiles::default(), Vendors::default(), None);
    data.loaded(None, Observed::default());
    let refresher = Refresher {
        data: Arc::new(data),
        client: fetcher(Proxy::Off).expect("造得出客户端"),
        cache: cache.clone(),
        version: None,
    };
    let server = Server::start(vec![reply]).await;
    let url = format!("{}/api.json", server.base_url);
    let started = Instant::now();
    assert_eq!(refresher.once(&url).await, Refreshed::Replaced);
    let fetched = started.elapsed();
    let (_, after_fetch) = sizes(&cache);
    let places = Places {
        snapshot: resources(),
        cache: Some(cache.clone()),
        program: std::env::current_exe().ok(),
    };
    let reading = places.clone();
    let (first, second) = tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        load(&reading).expect("读得出");
        let first = started.elapsed();
        // 等后台写完整理好的那一份（有的话）再读第二次。
        std::thread::sleep(Duration::from_millis(500));
        let started = Instant::now();
        load(&reading).expect("读得出");
        (first, started.elapsed())
    })
    .await
    .expect("没有 panic");
    let (files, total) = sizes(&cache);
    println!(
        "{label}: fetch {:.1} ms, first read {:.1} ms, second read {:.1} ms, cache after fetch {after_fetch} B, cache now {total} B {files:?}",
        fetched.as_secs_f64() * 1000.0,
        first.as_secs_f64() * 1000.0,
        second.as_secs_f64() * 1000.0,
    );
    drop(places);
    #[expect(clippy::let_underscore_must_use, reason = "删不掉就留在临时目录里")]
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "量尺：看耗时和字节，照 release 量"]
async fn measure_a_refresh_of_the_real_catalog() {
    let body = std::fs::read(resources().join("models-dev.json")).expect("有快照");
    for n in 1..=3 {
        round(
            &format!("plain-{n}"),
            Reply {
                status: 200,
                headers: vec![("ETag".to_string(), "\"m\"".to_string())],
                body: vec![Piece::Bytes(body.clone())],
            },
        )
        .await;
    }
    // 施工 LW-39 起请求压缩：假服务器照 models.dev 那样回 gzip。
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut encoder, &body).expect("压得了");
    let packed = encoder.finish().expect("压得了");
    println!("body {} B, gzip {} B", body.len(), packed.len());
    for n in 1..=3 {
        round(
            &format!("gzip-{n}"),
            Reply {
                status: 200,
                headers: vec![
                    ("ETag".to_string(), "\"m\"".to_string()),
                    ("Content-Encoding".to_string(), "gzip".to_string()),
                ],
                body: vec![Piece::Bytes(packed.clone())],
            },
        )
        .await;
    }
}
