//! 边收边写盘（施工 DL-4 C2）：哈希、大小和整个读进内存算的一样；超了上限的半截文件删掉。

use sha2::{Digest, Sha256};

use super::*;
use crate::test_support::Scratch;

#[test]
fn the_hash_and_size_match_reading_it_all_at_once() {
    let scratch = Scratch::new();
    let bytes: Vec<u8> = (0..200_000_u32).map(|n| (n % 251) as u8).collect();
    let to = scratch.path().join("package.miyu");
    let saved = save(&mut bytes.as_slice(), 1 << 20, &to).expect("写得进");
    assert_eq!(saved.sha256, hex(&Sha256::digest(&bytes)));
    assert_eq!(saved.size, bytes.len() as u64);
    assert_eq!(std::fs::read(&to).expect("在"), bytes);
    let exact = save(&mut bytes.as_slice(), bytes.len() as u64, &to);
    assert!(exact.is_ok(), "正好等于上限的收");
}

#[test]
fn over_the_limit_stops_and_removes_the_half_written_file() {
    let scratch = Scratch::new();
    let bytes = vec![7_u8; 200_000];
    let to = scratch.path().join("package.miyu");
    let saved = save(&mut bytes.as_slice(), 100_000, &to);
    assert_eq!(saved, Err("over 100000 bytes".to_string()));
    assert!(!to.exists(), "半截文件删掉了");
}
