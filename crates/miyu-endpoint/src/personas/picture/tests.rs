//! 人格图片与头像替换的原子性测试（施工 P-21）：拷贝失败、改名失败不丢旧图、不留临时文件；
//! 换扩展名后只剩新图；上次中断留下的临时文件能被清掉。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use miyu_kernel::id::ContentHash;

use super::source::Source;
use super::{Checked, Picture, replace};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("miyu-picture-test-{}-{n}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).expect("建临时目录");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn checked(picture: Picture, path: PathBuf, extension: &'static str, bytes: &[u8]) -> Checked {
    Checked {
        picture,
        source: Some((
            Source {
                path,
                hash: ContentHash::of(bytes),
                staged: false,
            },
            extension,
        )),
        expect: None,
    }
}

fn tmp_files(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .expect("读目录")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().to_string_lossy().into_owned();
            name.ends_with(".tmp").then_some(name)
        })
        .collect()
}

#[test]
fn replace_missing_source_keeps_old_picture_and_leaves_no_temp() {
    let scratch = Scratch::new();
    let dir = scratch.path().join("persona");
    fs::create_dir_all(&dir).expect("建目录");
    let old_bytes = b"old-background-png-content";
    let old_path = dir.join("background.png");
    fs::write(&old_path, old_bytes).expect("写旧图");
    let old_hash = ContentHash::of(old_bytes);

    let missing = scratch.path().join("does-not-exist.jpg");
    let req = checked(Picture::Background, missing, "jpg", b"missing");
    assert!(replace(&dir, &req).is_err(), "源文件不存在应报错");

    let still = fs::read(&old_path).expect("旧图必须原样留着");
    assert_eq!(ContentHash::of(&still), old_hash, "旧图哈希不能变");
    assert!(tmp_files(&dir).is_empty(), "目录里不能留临时文件");
}

#[test]
fn replace_rename_failure_keeps_old_picture_and_leaves_no_temp() {
    let scratch = Scratch::new();
    let dir = scratch.path().join("persona");
    fs::create_dir_all(&dir).expect("建目录");
    let old_bytes = b"old-background-png-content";
    let old_path = dir.join("background.png");
    fs::write(&old_path, old_bytes).expect("写旧图");
    let old_hash = ContentHash::of(old_bytes);

    // 目标名是一个非空目录，让改名失败。
    let blocking = dir.join("background.jpg");
    fs::create_dir_all(&blocking).expect("建挡路目录");
    fs::write(blocking.join("keep"), b"x").expect("写挡路文件");

    let new_bytes = b"new-background-jpg-content";
    let src = scratch.path().join("src.jpg");
    fs::write(&src, new_bytes).expect("写新图源文件");
    let req = checked(Picture::Background, src, "jpg", new_bytes);
    assert!(replace(&dir, &req).is_err(), "目标是非空目录时改名应报错");

    let still = fs::read(&old_path).expect("旧图必须原样留着");
    assert_eq!(ContentHash::of(&still), old_hash, "旧图哈希不能变");
    assert!(tmp_files(&dir).is_empty(), "失败后临时文件应被删掉");
}

#[test]
fn replace_avatar_failure_keeps_old_avatar_and_leaves_no_temp() {
    let scratch = Scratch::new();
    let dir = scratch.path().join("avatar");
    fs::create_dir_all(&dir).expect("建目录");
    let old_bytes = b"old-avatar-png-content";
    let old_path = dir.join("avatar.png");
    fs::write(&old_path, old_bytes).expect("写旧头像");
    let old_hash = ContentHash::of(old_bytes);

    // 1. 源文件不存在
    let missing = scratch.path().join("gone.jpg");
    let req = checked(Picture::Avatar, missing, "jpg", b"gone");
    assert!(replace(&dir, &req).is_err(), "头像源文件不存在应报错");
    assert_eq!(
        ContentHash::of(&fs::read(&old_path).expect("旧头像必须留着")),
        old_hash
    );
    assert!(tmp_files(&dir).is_empty(), "不能留临时文件");

    // 2. 改名失败（目标是非空目录）
    let blocking = dir.join("avatar.jpg");
    fs::create_dir_all(&blocking).expect("建挡路目录");
    fs::write(blocking.join("keep"), b"x").expect("写挡路文件");
    let new_bytes = b"new-avatar-jpg-content";
    let src = scratch.path().join("avatar-src.jpg");
    fs::write(&src, new_bytes).expect("写新头像源");
    let req = checked(Picture::Avatar, src, "jpg", new_bytes);
    assert!(replace(&dir, &req).is_err(), "头像改名失败应报错");
    assert_eq!(
        ContentHash::of(&fs::read(&old_path).expect("旧头像必须留着")),
        old_hash
    );
    assert!(tmp_files(&dir).is_empty(), "失败后临时文件应被删掉");
}

#[test]
fn replace_different_extension_removes_old_and_cleans_stale_tmp() {
    let scratch = Scratch::new();
    let dir = scratch.path().join("persona");
    fs::create_dir_all(&dir).expect("建目录");
    fs::write(dir.join("background.png"), b"old-png").expect("写旧图");
    // 模拟上次中断遗留的两个临时文件
    fs::write(dir.join(".background.png.tmp"), b"stale-png").expect("写旧临时文件");
    fs::write(dir.join(".background.jpg.tmp"), b"stale-jpg").expect("写同扩展名旧临时文件");

    let new_bytes = b"new-jpg-bytes";
    let src = scratch.path().join("src.jpg");
    fs::write(&src, new_bytes).expect("写新图源");
    let req = checked(Picture::Background, src, "jpg", new_bytes);
    replace(&dir, &req).expect("换图应成功");

    assert!(!dir.join("background.png").exists(), "旧扩展名文件应删掉");
    let got = fs::read(dir.join("background.jpg")).expect("新图应就位");
    assert_eq!(ContentHash::of(&got), ContentHash::of(new_bytes));
    assert!(tmp_files(&dir).is_empty(), "残留临时文件都应清掉");
}
