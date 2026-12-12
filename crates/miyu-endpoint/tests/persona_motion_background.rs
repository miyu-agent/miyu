//! 人格的动图、视频背景（施工 P-19，`internal/blueprint/personas.md`「主题色、背景图」）：真核心走一遍。GIF、MP4、WebM 照
//! 文件头认，存成 `background.<格式>`、`background_dark.<格式>`；读回来的回应带 `blob`（头照 `blob.get` 分块读）、`size`，
//! 只有不超过 5 MiB 的图另带整张的 `data`。

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use miyu_tool::picture::samples::{ebml, gif, mp4, png};

use crate::support::*;

async fn connected(home: &Home) -> Client {
    let mut client = Client::connect(crate::support::packaged::core(home));
    client.hello().await;
    client
}

/// 写进工作目录，经 `blob.put` 的 `path` 存（几 MiB 的放不进一行 base64），交回哈希。
async fn put(client: &mut Client, home: &Home, name: &str, bytes: &[u8]) -> String {
    let path = home.work.join(name);
    std::fs::write(&path, bytes).expect("写得进");
    let reply = client
        .call("p", "blob.put", json!({"path": path.to_string_lossy()}))
        .await;
    reply["result"]["blob"]
        .as_str()
        .unwrap_or_else(|| panic!("{reply}"))
        .to_string()
}

async fn set(client: &mut Client, params: Value) -> Value {
    client.call("s", "persona.set", params).await
}

/// 下面那一层的人格 `base`，什么图都没有。
fn base(home: &Home) {
    crate::support::packaged::samples(home);
    home.write(
        "opt/samples/personas/base/persona.toml",
        "[persona]\nname = \"底\"\n",
    );
}

/// 照 `blob.get` 一块块读回整份。
async fn whole(client: &mut Client, blob: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let got = client
            .call(
                "g",
                "blob.get",
                json!({"blob": blob, "offset": bytes.len()}),
            )
            .await;
        let data = STANDARD
            .decode(
                got["result"]["data"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{got}")),
            )
            .expect("是 base64");
        if data.is_empty() {
            return bytes;
        }
        bytes.extend(data);
    }
}

#[tokio::test]
async fn a_big_gif_and_an_mp4_are_kept_and_read_back_through_blobs() {
    let home = Home::new();
    base(&home);
    let mut client = connected(&home).await;
    let moving = gif(640, 360, 2, 6 * 1024 * 1024);
    let video = mp4(3 * 1024 * 1024);
    let light = put(&mut client, &home, "light.gif", &moving).await;
    let dark = put(&mut client, &home, "dark.mp4", &video).await;
    let changed = set(
        &mut client,
        json!({"persona": "base", "background": {"blob": light}, "background_dark": {"blob": dark}}),
    )
    .await;
    assert!(changed["result"]["background"].is_string(), "{changed}");
    assert!(
        changed["result"]["background_dark"].is_string(),
        "{changed}"
    );
    let dir = home.root.personas().join("base");
    assert!(dir.join("background.gif").is_file());
    assert!(dir.join("background_dark.mp4").is_file());

    for (method, field, bytes, media_type) in [
        ("persona.background", "background", &moving, "image/gif"),
        (
            "persona.background_dark",
            "background_dark",
            &video,
            "video/mp4",
        ),
    ] {
        let read = client.call("r", method, json!({"persona": "base"})).await;
        let result = &read["result"];
        assert_eq!(
            (
                result[field].clone(),
                result["media_type"].clone(),
                result["size"].clone()
            ),
            (
                changed["result"][field].clone(),
                json!(media_type),
                json!(bytes.len())
            ),
            "{method}"
        );
        assert!(
            result.get("data").is_none(),
            "超过 5 MiB 的、视频不带整张：{method}"
        );
        let blob = result["blob"].as_str().unwrap_or_else(|| panic!("{read}"));
        assert_eq!(&whole(&mut client, blob).await, bytes, "{method}");
    }
}

#[tokio::test]
async fn a_small_picture_still_carries_its_data_and_a_webm_is_known() {
    let home = Home::new();
    base(&home);
    let mut client = connected(&home).await;
    let still = png(64, 36, false);
    let small = put(&mut client, &home, "still.png", &still).await;
    let webm = put(&mut client, &home, "dark.webm", &ebml("webm", 1024)).await;
    let changed = set(
        &mut client,
        json!({"persona": "base", "background": {"blob": small}, "background_dark": {"blob": webm}}),
    )
    .await;
    assert!(
        changed["result"]["background_dark"].is_string(),
        "{changed}"
    );
    assert!(
        home.root
            .personas()
            .join("base/background_dark.webm")
            .is_file()
    );
    let read = client
        .call("r", "persona.background", json!({"persona": "base"}))
        .await;
    assert_eq!(
        STANDARD
            .decode(
                read["result"]["data"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{read}"))
            )
            .expect("是 base64"),
        still,
        "小的静态图照旧带整张"
    );
    assert!(read["result"]["blob"].is_string(), "{read}");
    let dark = client
        .call("r", "persona.background_dark", json!({"persona": "base"}))
        .await;
    assert_eq!(dark["result"]["media_type"], "video/webm", "{dark}");
}

#[tokio::test]
async fn what_is_not_a_picture_or_a_video_and_too_wide_gifs_are_refused() {
    let home = Home::new();
    base(&home);
    let mut client = connected(&home).await;
    for (name, bytes) in [
        ("a.txt", b"just words\n".to_vec()),
        ("a.mkv", ebml("matroska", 64)),
        ("cut.mp4", mp4(0)[..7].to_vec()),
    ] {
        let blob = put(&mut client, &home, name, &bytes).await;
        let reply = set(
            &mut client,
            json!({"persona": "base", "background_dark": {"blob": blob}}),
        )
        .await;
        assert_eq!(
            reason(&reply),
            Some("background_not_image"),
            "{name}：{reply}"
        );
    }
    let wide = put(&mut client, &home, "wide.gif", &gif(5000, 100, 2, 0)).await;
    let reply = set(
        &mut client,
        json!({"persona": "base", "background": {"blob": wide}}),
    )
    .await;
    assert_eq!(reason(&reply), Some("background_too_big"), "{reply}");
    assert_eq!(
        (
            reply["error"]["data"]["width"].clone(),
            reply["error"]["data"]["max_side"].clone(),
            reply["error"]["data"]["max_bytes"].clone()
        ),
        (json!(5000), json!(4096), json!(100 * 1024 * 1024)),
        "动图照背景的上限（施工 P-20：100 MiB）"
    );
    let avatar = put(&mut client, &home, "face.gif", &gif(64, 64, 2, 0)).await;
    let reply = set(
        &mut client,
        json!({"persona": "base", "avatar": {"blob": avatar}}),
    )
    .await;
    assert_eq!(
        reason(&reply),
        Some("avatar_not_image"),
        "头像照旧只收静态图：{reply}"
    );
    assert!(!home.root.personas().join("base").exists(), "什么都没写");
}
