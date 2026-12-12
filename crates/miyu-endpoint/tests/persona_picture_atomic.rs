//! 人格图片和头像原子替换、多图 `expect` 统一校验（施工 P-21）：
//! - 两张图一起写、第二张 `expect` 冲突时：第一张图、设置、人格正文都不变；
//! - 改名失败（目标是非空目录）时：报错，旧图哈希不变，目录里不留临时文件；
//! - 账号头像（`account.set_avatar`）走同一个 `replace`，改名失败同样不丢旧头像；
//! - 成功换成不同扩展名时：只剩新图，读回哈希一致，上次中断留下的 `.tmp` 被清掉。

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use miyu_kernel::id::ContentHash;
use miyu_session::testkit::Script;
use serde_json::{Value, json};

use crate::attach::png;
use crate::support::*;

async fn connected(home: &Home) -> Client {
    let mut client = Client::connect(crate::support::packaged::core(home));
    client.hello().await;
    client
}

async fn put(client: &mut Client, bytes: &[u8], name: &str) -> String {
    let reply = client
        .call(
            "p",
            "blob.put",
            json!({"data": STANDARD.encode(bytes), "name": name}),
        )
        .await;
    reply["result"]["blob"]
        .as_str()
        .unwrap_or_else(|| panic!("{reply}"))
        .to_string()
}

fn jpeg(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(RgbImage::from_pixel(width, height, Rgb(rgb)))
        .write_to(&mut out, ImageFormat::Jpeg)
        .expect("编得了 JPEG");
    out.into_inner()
}

fn tmp_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .expect("读目录")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().to_string_lossy().into_owned();
            name.ends_with(".tmp").then_some(name)
        })
        .collect()
}

fn why(reply: &Value) -> &str {
    reply["error"]["data"]["reason"].as_str().unwrap_or("ok")
}

#[tokio::test]
async fn two_pictures_second_expect_conflict_leaves_first_settings_and_prompt_unchanged() {
    let home = Home::new();
    let mut client = connected(&home).await;

    let avatar1 = png(32, 32);
    let bg1 = png(48, 32);
    let avatar1_blob = put(&mut client, &avatar1, "a1.png").await;
    let bg1_blob = put(&mut client, &bg1, "b1.png").await;

    let created = client
        .call(
            "c1",
            "persona.set",
            json!({
                "changes": [{"key": "persona.name", "value": "旧名"}],
                "prompts": {"persona": {"text": "旧正文"}},
                "avatar": {"blob": avatar1_blob},
                "background": {"blob": bg1_blob},
            }),
        )
        .await;
    let id = created["result"]["persona"]
        .as_str()
        .unwrap_or_else(|| panic!("{created}"))
        .to_string();
    let avatar1_ver = created["result"]["avatar"]
        .as_str()
        .expect("有头像版本")
        .to_string();
    let bg1_ver = created["result"]["background"]
        .as_str()
        .expect("有背景版本")
        .to_string();

    let avatar2 = jpeg(32, 32, [10, 20, 30]);
    let bg2 = jpeg(48, 32, [40, 50, 60]);
    let avatar2_blob = put(&mut client, &avatar2, "a2.jpg").await;
    let bg2_blob = put(&mut client, &bg2, "b2.jpg").await;

    // 第一张头像 expect 正确，第二张背景 expect 冲突，同时改设置与正文
    let conflict = client
        .call(
            "c2",
            "persona.set",
            json!({
                "persona": id,
                "changes": [{"key": "persona.name", "value": "新名"}],
                "prompts": {"persona": {"text": "新正文"}},
                "avatar": {"blob": avatar2_blob, "expect": avatar1_ver},
                "background": {"blob": bg2_blob, "expect": "0000000000000000"},
            }),
        )
        .await;
    assert_eq!(why(&conflict), "persona_conflict", "{conflict}");

    // 确认设置、正文、第一张图（头像）、第二张图（背景）全部没动
    let got = client
        .call("g1", "persona.get", json!({"persona": id}))
        .await;
    assert_eq!(got["result"]["name"], "旧名", "设置不能被改：{got}");
    assert_eq!(
        got["result"]["avatar"],
        json!(avatar1_ver),
        "第一张图不能被改：{got}"
    );
    assert_eq!(
        got["result"]["background"],
        json!(bg1_ver),
        "第二张图不能被改：{got}"
    );
    let read_prompt = client
        .call(
            "r1",
            "persona.read",
            json!({"persona": id, "prompt": "persona"}),
        )
        .await;
    assert_eq!(
        read_prompt["result"]["text"], "旧正文",
        "人格正文不能被改：{read_prompt}"
    );
    let dir = home.root.personas().join(&id);
    assert_eq!(
        ContentHash::of(&std::fs::read(dir.join("avatar.png")).expect("旧头像仍在")),
        ContentHash::of(&avatar1)
    );
    assert!(!dir.join("avatar.jpg").exists(), "新头像不能落地");
}

#[tokio::test]
async fn persona_background_rename_failure_keeps_old_and_cleans_tmp() {
    let home = Home::new();
    let mut client = connected(&home).await;

    let bg1 = png(32, 32);
    let bg1_blob = put(&mut client, &bg1, "bg1.png").await;
    let created = client
        .call(
            "c1",
            "persona.set",
            json!({
                "changes": [{"key": "persona.name", "value": "测试"}],
                "background": {"blob": bg1_blob},
            }),
        )
        .await;
    let id = created["result"]["persona"]
        .as_str()
        .unwrap_or_else(|| panic!("{created}"))
        .to_string();
    let bg1_ver = created["result"]["background"]
        .as_str()
        .expect("有背景版本")
        .to_string();

    // 在目标位置放一个非空目录让改名失败
    let dir = home.root.personas().join(&id);
    std::fs::create_dir_all(dir.join("background.jpg")).expect("建挡路目录");
    std::fs::write(dir.join("background.jpg/keep"), b"x").expect("写挡路文件");

    let bg2 = jpeg(40, 40, [100, 110, 120]);
    let bg2_blob = put(&mut client, &bg2, "bg2.jpg").await;
    let failed = client
        .call(
            "c2",
            "persona.set",
            json!({"persona": id, "background": {"blob": bg2_blob}}),
        )
        .await;
    assert!(failed.get("error").is_some(), "改名失败应报错：{failed}");

    let still = std::fs::read(dir.join("background.png")).expect("旧背景必须留着");
    assert_eq!(ContentHash::of(&still), ContentHash::of(&bg1));
    assert!(tmp_files(&dir).is_empty(), "不能留临时文件");
    let read_bg = client
        .call("r1", "persona.background", json!({"persona": id}))
        .await;
    assert_eq!(read_bg["result"]["background"], json!(bg1_ver));
}

#[tokio::test]
async fn account_avatar_rename_failure_keeps_old_and_cleans_tmp() {
    let home = Home::new();
    let core = home.core(&Script::new([]));
    let mut head = Client::connect(Arc::clone(&core));
    head.hello().await;

    let old_avatar = png(32, 32);
    let old_blob = put(&mut head, &old_avatar, "old.png").await;
    let set = head
        .call("a1", "account.set_avatar", json!({"blob": old_blob}))
        .await;
    let old_ver = set["result"]["avatar"]
        .as_str()
        .unwrap_or_else(|| panic!("{set}"))
        .to_string();

    let dir = home.root.avatar_dir();
    std::fs::create_dir_all(dir.join("avatar.jpg")).expect("建挡路目录");
    std::fs::write(dir.join("avatar.jpg/keep"), b"x").expect("写挡路文件");

    let new_avatar = jpeg(32, 32, [70, 80, 90]);
    let new_blob = put(&mut head, &new_avatar, "new.jpg").await;
    let failed = head
        .call("a2", "account.set_avatar", json!({"blob": new_blob}))
        .await;
    assert!(
        failed.get("error").is_some(),
        "头像改名失败应报错：{failed}"
    );

    let still = std::fs::read(dir.join("avatar.png")).expect("旧头像必须留着");
    assert_eq!(ContentHash::of(&still), ContentHash::of(&old_avatar));
    assert!(tmp_files(&dir).is_empty(), "不能留临时文件");
    let read = head.call("a3", "account.avatar", json!({})).await;
    assert_eq!(read["result"]["avatar"], json!(old_ver));
}

#[tokio::test]
async fn persona_picture_extension_switch_and_stale_tmp_cleanup() {
    let home = Home::new();
    let mut client = connected(&home).await;

    let bg1 = png(32, 32);
    let bg1_blob = put(&mut client, &bg1, "bg1.png").await;
    let created = client
        .call(
            "c1",
            "persona.set",
            json!({
                "changes": [{"key": "persona.name", "value": "换格式"}],
                "background": {"blob": bg1_blob},
            }),
        )
        .await;
    let id = created["result"]["persona"]
        .as_str()
        .unwrap_or_else(|| panic!("{created}"))
        .to_string();
    let dir = home.root.personas().join(&id);
    std::fs::write(dir.join(".background.png.tmp"), b"stale1").expect("写残留临时文件");
    std::fs::write(dir.join(".background.jpg.tmp"), b"stale2").expect("写残留临时文件");

    let bg2 = jpeg(40, 40, [12, 34, 56]);
    let bg2_blob = put(&mut client, &bg2, "bg2.jpg").await;
    let updated = client
        .call(
            "c2",
            "persona.set",
            json!({"persona": id, "background": {"blob": bg2_blob}}),
        )
        .await;
    assert!(updated.get("result").is_some(), "{updated}");

    assert!(!dir.join("background.png").exists(), "旧扩展名文件应删掉");
    assert!(dir.join("background.jpg").is_file(), "新扩展名文件应存在");
    assert!(tmp_files(&dir).is_empty(), "所有临时文件都应清掉");

    let read_bg = client
        .call("r1", "persona.background", json!({"persona": id}))
        .await;
    let decoded = STANDARD
        .decode(read_bg["result"]["data"].as_str().expect("有数据"))
        .expect("是 base64");
    assert_eq!(ContentHash::of(&decoded), ContentHash::of(&bg2));
}
