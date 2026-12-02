//! 平常不强制写盘（施工 IO-1，`store.md` 第 9 条）：存、照文件存、分块上传收齐，blob 目录里一次都没有强制写盘；策略快照照旧
//! 强制写（`put_durable`）。断电时还没写全、最终的名字上长短不对的那一份，再存一遍同样的内容时重写，不是永远坏着。

use super::*;
use crate::testkit::forced_under;

#[test]
fn putting_forces_nothing_to_disk() {
    let scratch = Scratch::new();
    let blobs = blobs_in(&scratch);
    blobs.put(b"one picture").unwrap();
    blobs.put(b"one picture").unwrap();
    let source = scratch.path().join("output.txt");
    fs::write(&source, b"a background command's output").unwrap();
    blobs.put_file(&source, |_| {}).unwrap();
    let content = b"an upload in two blocks".to_vec();
    let upload = blobs.create_upload("io1").unwrap();
    blobs.write_upload_chunk(&upload, 0, &content[..8]).unwrap();
    blobs.write_upload_chunk(&upload, 8, &content[8..]).unwrap();
    blobs
        .finish_upload(&upload, &ContentHash::of(&content))
        .unwrap();
    assert_eq!(forced_under(&scratch.path().join("blobs")), 0);
}

#[test]
fn a_policy_snapshot_is_forced_to_disk_even_when_it_is_already_there() {
    let scratch = Scratch::new();
    let blobs = blobs_in(&scratch);
    let hash = blobs.put_durable(b"{\"snapshot\":1}").unwrap();
    let path = blobs.path(&hash);
    assert_eq!(forced_under(&path), 1, "写进去的那一份强制写了");
    // 连同它的目录：Unix 上同步前两位的目录，Windows 上不用同步目录（`store.md` 第 4 条第 6 款）。
    #[cfg(unix)]
    assert_eq!(forced_under(path.parent().unwrap()), 2);
    // 已经有了的那一份：Windows 上只读打开去同步报拒绝访问，同样设置的第二个会话就造不出来（施工 WIN-7，改前 Windows 上
    // 这一行红）。
    assert_eq!(blobs.put_durable(b"{\"snapshot\":1}").unwrap(), hash);
    assert_eq!(forced_under(&path), 2, "已经有了的也强制写一遍");
}

#[test]
fn a_blob_left_short_by_a_power_cut_is_rewritten_by_the_next_put() {
    // 断电时系统还没把它写全：最终的名字在，内容只有一截。取的时候照对不上报；再存一遍同样的内容时照没有重写。
    let scratch = Scratch::new();
    let blobs = blobs_in(&scratch);
    let content = b"a screenshot the person pasted".to_vec();
    let hash = blobs.put(&content).unwrap();
    fs::write(blobs.path(&hash), &content[..6]).unwrap();
    assert!(matches!(blobs.get(&hash), Err(BlobError::Corrupt(_))));
    assert_eq!(blobs.put(&content).unwrap(), hash);
    assert_eq!(blobs.get(&hash).unwrap(), content, "重写了");
    // 空的（系统一个字节都还没写）也一样；照文件存的、分块收齐的同一个办法。
    fs::write(blobs.path(&hash), b"").unwrap();
    let source = scratch.path().join("again.txt");
    fs::write(&source, &content).unwrap();
    assert_eq!(blobs.put_file(&source, |_| {}).unwrap(), hash);
    assert_eq!(blobs.get(&hash).unwrap(), content, "照文件存的也重写");
    fs::write(blobs.path(&hash), b"").unwrap();
    let upload = blobs.create_upload("io1-short").unwrap();
    blobs.write_upload_chunk(&upload, 0, &content).unwrap();
    blobs.finish_upload(&upload, &hash).unwrap();
    assert_eq!(blobs.get(&hash).unwrap(), content, "分块收齐的也重写");
    assert!(!upload.exists());
}

#[test]
fn a_blob_lost_to_a_power_cut_reads_as_missing() {
    // 断电时还没写到盘上，最终的名字整个没了：引用它的事件可能还在。取、核对、读一段都照没有报，用的一方照缺了办。
    let scratch = Scratch::new();
    let blobs = blobs_in(&scratch);
    let hash = blobs.put(b"gone after the power cut").unwrap();
    fs::remove_file(blobs.path(&hash)).unwrap();
    assert!(matches!(blobs.get(&hash), Err(BlobError::Missing(_))));
    assert!(matches!(blobs.check(&hash), Err(BlobError::Missing(_))));
    assert!(matches!(
        blobs.read_range(&hash, 0, 10),
        Err(BlobError::Missing(_))
    ));
    assert_eq!(blobs.put(b"gone after the power cut").unwrap(), hash);
    assert_eq!(blobs.get(&hash).unwrap(), b"gone after the power cut");
}
