//! 缓存里不留原文（施工 LW-39，`internal/blueprint/models.md`「怎么走」第二条第 3 条）：后台更新请求压缩、只写整理好的一份，
//! 删掉以前留下的；以前的程序留在缓存里的原文读一次就改存；缓存里没有读得了的一份时，`meta` 再新也照没有算，要了就取。

use std::collections::BTreeSet;
use std::io::Write;
use std::time::Duration;

use tokio::sync::{mpsc, watch};

use miyu_core::models::catalog::{FILE, META, Meta, Places, compact};
use miyu_core::models::digest;
use miyu_core::models::refresh::{Refreshed, Schedule};
use miyu_http::testkit::{Piece, Reply, Server};
use miyu_models::catalog::CatalogSource;
use miyu_session::CatalogWant;

use crate::catalog::{Dir, NEW, OLD, catalog, data, has, put, refresher};

fn gzip(text: &str) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(text.as_bytes()).expect("压得了");
    encoder.finish().expect("压得了")
}

/// 目录里的文件名，排好。
fn names(dir: &std::path::Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .expect("读得了")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

#[tokio::test]
async fn a_refresh_asks_for_gzip_and_keeps_only_the_compact_copy() {
    let dir = Dir::new();
    let data = data();
    let refresher = refresher(&dir, &data);
    // 以前的程序留下的原文、快照整理好的一份、别的写法版本的一份：拉到新的以后都用不着了。
    for name in [FILE, digest::FILE, "models-dev.compact-v1.json"] {
        std::fs::write(refresher.cache.join(name), "{}").expect("写得进");
    }
    let server = Server::start(vec![Reply {
        status: 200,
        headers: vec![
            ("Content-Encoding".to_string(), "gzip".to_string()),
            ("ETag".to_string(), "W/\"v1\"".to_string()),
        ],
        body: vec![Piece::Bytes(gzip(&catalog("fresh")))],
    }])
    .await;
    let url = format!("{}/api.json", server.base_url);
    assert_eq!(refresher.once(&url).await, Refreshed::Replaced);
    assert_eq!(server.received()[0].header("accept-encoding"), Some("gzip"));
    let loaded = data.catalog().expect("换上了");
    assert!(loaded.catalog.model("p", "fresh").is_some());
    let kept = compact(&refresher.cache);
    let expected: BTreeSet<String> = [
        META.to_string(),
        kept.file_name()
            .expect("有名字")
            .to_string_lossy()
            .into_owned(),
    ]
    .into();
    assert_eq!(names(&refresher.cache), expected, "只留整理好的一份和 meta");
    assert_eq!(
        Meta::read(&refresher.cache).and_then(|meta| meta.etag),
        Some("W/\"v1\"".to_string())
    );
    // 下次起来照它读：快照旧，读的是缓存里整理好的那一份。
    let places = Places {
        snapshot: dir.at("snapshot"),
        cache: Some(refresher.cache.clone()),
        program: None,
    };
    put(&places.snapshot, &catalog("old"), Some(OLD), None);
    assert_eq!(has(&places, "fresh"), Some((true, CatalogSource::Cache)));
}

#[test]
fn an_old_raw_copy_in_the_cache_is_read_once_and_kept_compact() {
    let dir = Dir::new();
    let places = Places {
        snapshot: dir.at("snapshot"),
        cache: Some(dir.at("cache")),
        program: None,
    };
    put(&places.snapshot, &catalog("old"), Some(OLD), None);
    // 以前的程序拉到的：原文和 meta。
    put(
        dir.at("cache").as_path(),
        &catalog("raw"),
        Some(NEW),
        Some("\"e\""),
    );
    assert_eq!(has(&places, "raw"), Some((true, CatalogSource::Cache)));
    let cache = dir.at("cache");
    assert!(!cache.join(FILE).exists(), "原文删掉了");
    assert!(compact(&cache).is_file(), "改存成整理好的");
    // 再读照整理好的那一份。
    assert_eq!(has(&places, "raw"), Some((true, CatalogSource::Cache)));
    // 整理好的坏了：退回快照。
    std::fs::write(compact(&cache), "{").expect("写得进");
    assert_eq!(has(&places, "old"), Some((true, CatalogSource::Snapshot)));
}

#[tokio::test]
async fn with_no_readable_copy_a_fresh_want_fetches_at_once() {
    let dir = Dir::new();
    let data = data();
    let refresher = refresher(&dir, &data);
    // 刚拉过（`meta` 是新的），可缓存里没有这个程序读得了的一份（例如写法换了版本）。
    let now = miyu_kernel::time::Timestamp::from_unix_millis(
        i64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("时钟对")
                .as_millis(),
        )
        .expect("放得下"),
    )
    .expect("时刻对")
    .to_string();
    let meta = Meta {
        source: "https://models.dev/api.json".to_string(),
        fetched: now,
        etag: Some("\"old\"".to_string()),
        missing: Vec::new(),
    };
    std::fs::write(refresher.cache.join(META), meta.to_json()).expect("写得进");
    std::fs::write(refresher.cache.join("models-dev.compact-v1.json"), "{}").expect("写得进");
    let server = Server::start(vec![Reply {
        status: 200,
        headers: Vec::new(),
        body: vec![Piece::Bytes(catalog("again").into_bytes())],
    }])
    .await;
    let (sender, receiver) = watch::channel(Schedule {
        update: true,
        url: Some(format!("{}/api.json", server.base_url)),
        every: Duration::from_secs(86_400),
    });
    let (wanted, wants) = mpsc::unbounded_channel();
    wanted.send(CatalogWant::Fresh).expect("收得到");
    let running = tokio::spawn(refresher.run(receiver, wants));
    let waited = tokio::time::timeout(Duration::from_secs(10), async {
        while data.catalog().is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(waited.is_ok(), "马上拉了");
    assert_eq!(
        server.received()[0].header("if-none-match"),
        None,
        "手里没有一份，不带 ETag"
    );
    drop(sender);
    running.await.expect("没有 panic");
}
