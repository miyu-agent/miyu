//! 挪进 blob（施工 AUD-8）：挪完原来那一份不在了、blob 只有一份；同样的内容已经有了的，删掉原来的、还是那一个。

use std::fs;

use super::*;

/// 一个数据根样子的临时目录：用完删掉。
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("miyu-blob-adopt-{name}-{}", std::process::id()));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).unwrap();
    // blob 只在数据根里建目录（施工 TMP-1）：写上标记。
    fs::write(dir.join(crate::root::MARKER), crate::root::MARKER_TEXT).unwrap();
    dir
}

#[test]
fn a_file_is_moved_in_not_copied() {
    let dir = scratch("move");
    let blobs = Blobs::new(dir.join("blobs"));
    let source = dir.join("j1.out");
    fs::write(&source, b"line one\nline two\n").unwrap();
    let mut seen = Vec::new();
    let hash = blobs
        .adopt(&source, |bytes| seen.extend_from_slice(bytes))
        .expect("挪得进");
    assert_eq!(hash, ContentHash::of(b"line one\nline two\n"));
    assert_eq!(seen, b"line one\nline two\n", "读到的都交给了 each");
    assert!(!source.exists(), "原来那一份不在了");
    assert_eq!(blobs.get(&hash).expect("在"), b"line one\nline two\n");

    fs::write(&source, b"line one\nline two\n").unwrap();
    assert_eq!(blobs.adopt(&source, |_| {}).expect("挪得进"), hash);
    assert!(!source.exists(), "已经有了的，删掉原来的");
    let kept = fs::read_dir(blobs.path(&hash).parent().unwrap())
        .unwrap()
        .count();
    assert_eq!(kept, 1, "还是那一个");
    assert!(blobs.adopt(&source, |_| {}).is_err(), "没有的报错");
    fs::remove_dir_all(&dir).unwrap();
}
