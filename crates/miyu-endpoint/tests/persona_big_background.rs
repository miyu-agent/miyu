//! 人格的大背景和回收（施工 P-20，`internal/blueprint/personas.md`「主题色、背景图」）：带 `purpose` 的上传最大 100 MiB，
//! 不进共用的 blob 存处；`persona.set` 用掉以后删掉暂存；读回来的 `blob` 照人格目录里那一张读；换几次以后只剩最新的。

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use miyu_kernel::id::ContentHash;
use miyu_tool::picture::samples::mp4;

use crate::support::*;

const MIB: usize = 1024 * 1024;

async fn connected(home: &Home) -> Client {
    let mut client = Client::connect(crate::support::packaged::core(home));
    client.hello().await;
    client
}

/// 分块传一份（一块 512 KiB），`purpose` 写了的照背景传；交回 `blob.close` 的回应。
async fn upload(client: &mut Client, bytes: &[u8], purpose: Option<&str>) -> Value {
    let mut open = json!({"name": "clip.mp4", "size": bytes.len(), "media_type": "video/mp4"});
    if let Some(purpose) = purpose {
        open["purpose"] = json!(purpose);
    }
    let opened = client.call("o", "blob.open", open).await;
    let id = opened["result"]["upload"]
        .as_str()
        .unwrap_or_else(|| panic!("{opened}"))
        .to_string();
    for (n, chunk) in bytes.chunks(512 * 1024).enumerate() {
        let wrote = client
            .call(
                "w",
                "blob.write",
                json!({"upload": id, "offset": n * 512 * 1024, "data": STANDARD.encode(chunk)}),
            )
            .await;
        assert!(wrote["result"]["received"].is_u64(), "{wrote}");
    }
    client.call("c", "blob.close", json!({"upload": id})).await
}

/// 下面那一层的人格 `base`。
fn base(home: &Home) {
    crate::support::packaged::samples(home);
    home.write(
        "opt/samples/personas/base/persona.toml",
        "[persona]\nname = \"底\"\n",
    );
}

/// 共用存处里有没有这一份。
fn in_store(home: &Home, hash: &str) -> bool {
    let hash = ContentHash::parse(hash).expect("是哈希");
    home.root
        .blobs()
        .join(&hash.hex()[..2])
        .join(hash.hex())
        .exists()
}

/// 暂存的背景还剩几个。
fn staged(home: &Home) -> usize {
    std::fs::read_dir(home.root.blobs().join("tmp"))
        .map(|dir| {
            dir.flatten()
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with("background-")
                })
                .count()
        })
        .unwrap_or(0)
}

/// 不一样的一段视频：`n` 写进开头后面一点，内容各不相同。
fn clip(size: usize, n: u8) -> Vec<u8> {
    let mut bytes = mp4(size - 24);
    bytes[30] = n;
    bytes
}

#[tokio::test]
async fn only_a_background_upload_may_go_past_twenty_mib() {
    let home = Home::new();
    let mut client = connected(&home).await;
    let size = 22 * MIB;
    let plain = client
        .call("o", "blob.open", json!({"name": "a.mp4", "size": size}))
        .await;
    assert_eq!(reason(&plain), Some("attachment_too_big"), "{plain}");
    let other = client
        .call(
            "o",
            "blob.open",
            json!({"name": "a.mp4", "size": 1, "purpose": "wallpaper"}),
        )
        .await;
    assert_eq!(reason(&other), Some("bad_params"), "{other}");
    let over = client
        .call(
            "o",
            "blob.open",
            json!({"name": "a.mp4", "size": 100 * MIB + 1, "purpose": "persona_background"}),
        )
        .await;
    assert_eq!(
        (reason(&over), over["error"]["data"]["max_bytes"].clone()),
        (Some("background_too_big"), json!(100 * MIB)),
        "背景的上传超了照背景说（2026-12-12 实测：原来说「附件最大 20 MiB」）：{over}"
    );
    let ok = client
        .call(
            "o",
            "blob.open",
            json!({"name": "a.mp4", "size": 100 * MIB, "purpose": "persona_background"}),
        )
        .await;
    assert!(
        ok["result"]["upload"].is_string(),
        "正好 100 MiB 的能开：{ok}"
    );
}

#[tokio::test]
async fn a_big_video_lives_only_in_the_persona_and_is_read_back_through_blob_get() {
    let home = Home::new();
    base(&home);
    let mut client = connected(&home).await;
    let video = clip(22 * MIB, 1);
    let closed = upload(&mut client, &video, Some("persona_background")).await;
    let blob = closed["result"]["blob"]
        .as_str()
        .unwrap_or_else(|| panic!("{closed}"))
        .to_string();
    assert!(!in_store(&home, &blob), "背景的上传不进共用的存处");
    let fetched = client
        .call("g", "blob.get", json!({"blob": blob, "length": 0}))
        .await;
    assert_eq!(
        reason(&fetched),
        Some("unknown_blob"),
        "暂存的谁都读不到：{fetched}"
    );
    let set = client
        .call(
            "s",
            "persona.set",
            json!({"persona": "base", "background_dark": {"blob": blob}}),
        )
        .await;
    assert!(set["result"]["background_dark"].is_string(), "{set}");
    assert_eq!(staged(&home), 0, "用掉了的暂存删掉");
    let file = home.root.personas().join("base/background_dark.mp4");
    assert_eq!(
        std::fs::metadata(&file).map(|m| m.len()).ok(),
        Some(video.len() as u64)
    );

    let read = client
        .call("r", "persona.background_dark", json!({"persona": "base"}))
        .await;
    assert_eq!(read["result"]["blob"], json!(blob), "{read}");
    assert!(read["result"].get("data").is_none());
    assert!(!in_store(&home, &blob), "读的时候也不往存处里存");
    let mut back = Vec::new();
    while back.len() < video.len() {
        let got = client
            .call("g", "blob.get", json!({"blob": blob, "offset": back.len()}))
            .await;
        let data = STANDARD
            .decode(
                got["result"]["data"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{got}")),
            )
            .expect("是 base64");
        assert!(!data.is_empty(), "读到头以前不能是空的");
        back.extend(data);
    }
    assert!(back == video, "照人格目录里那一张读回原样");
}

#[tokio::test]
async fn three_swaps_leave_only_the_last_background() {
    let home = Home::new();
    base(&home);
    let mut client = connected(&home).await;
    let mut hashes = Vec::new();
    for n in 1..=3 {
        let closed = upload(&mut client, &clip(MIB, n), Some("persona_background")).await;
        let blob = closed["result"]["blob"]
            .as_str()
            .expect("有哈希")
            .to_string();
        let set = client
            .call(
                "s",
                "persona.set",
                json!({"persona": "base", "background": {"blob": blob}}),
            )
            .await;
        assert!(set["result"]["background"].is_string(), "{set}");
        let read = client
            .call("r", "persona.background", json!({"persona": "base"}))
            .await;
        assert_eq!(read["result"]["blob"], json!(blob), "{read}");
        hashes.push(blob);
    }
    assert_eq!(staged(&home), 0);
    for blob in &hashes {
        assert!(!in_store(&home, blob), "存处里没有背景：{blob}");
    }
    let names: Vec<String> = std::fs::read_dir(home.root.personas().join("base"))
        .expect("有目录")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("background"))
        .collect();
    assert_eq!(names, ["background.mp4"]);
    let last = std::fs::read(home.root.personas().join("base/background.mp4")).expect("在");
    assert!(last == clip(MIB, 3), "人格目录里是最新的那一个");
    let old = client
        .call("g", "blob.get", json!({"blob": hashes[0], "length": 0}))
        .await;
    assert_eq!(reason(&old), Some("unknown_blob"), "换掉的读不到了：{old}");
}

#[tokio::test]
async fn a_video_over_one_hundred_mib_in_the_store_is_refused() {
    let home = Home::new();
    base(&home);
    let mut client = connected(&home).await;
    // 照存处的样子塞一份：开头是 MP4，整个是稀疏文件，不占内存
    let head = mp4(0);
    let size = 100 * MIB as u64 + 1;
    let mut hasher = miyu_kernel::id::Hasher::default();
    hasher.update(&head);
    let zeros = vec![0u8; MIB];
    let mut left = size - head.len() as u64;
    while left > 0 {
        let n = left.min(MIB as u64) as usize;
        hasher.update(&zeros[..n]);
        left -= n as u64;
    }
    let hash = hasher.finish();
    let dir = home.root.blobs().join(&hash.hex()[..2]);
    std::fs::create_dir_all(&dir).expect("建得了");
    let file = std::fs::File::create(dir.join(hash.hex())).expect("写得了");
    std::io::Write::write_all(&mut &file, &head).expect("写得了");
    file.set_len(size).expect("放得下");
    let reply = client
        .call(
            "s",
            "persona.set",
            json!({"persona": "base", "background": {"blob": hash.as_str()}}),
        )
        .await;
    assert_eq!(reason(&reply), Some("background_too_big"), "{reply}");
    assert_eq!(
        reply["error"]["data"]["max_bytes"],
        json!(100 * MIB),
        "{reply}"
    );
}
