//! `jobs output` 读后台命令的输出，一截是二进制的（施工 SH-5，`internal/blueprint/tools/jobs.md`「怎么走」第 3 条）：那一截换成
//! `Binary output, {bytes} bytes, not shown.`，前后的文本、分页的位置照旧；同一页读两次一样；子代理的回答不看。

use serde_json::json;

use crate::jobs::{Port, jobs, text};

/// 照一个简单的线性同余造 `len` 个看着随机的字节，再照 `shell/background.rs` 那样有损解成字（写盘的就是这个样子）。
fn garbage(seed: u32, len: usize) -> String {
    let mut state = seed;
    let bytes: Vec<u8> = (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// 读 `j1` 的输出，从第 `offset` 行起。
async fn page(command: &str, offset: u64) -> String {
    let mut port = Port::new();
    port.command = Some(command.to_string());
    let done = jobs(
        Some(port),
        json!({ "action": "output", "id": "j1", "offset": offset }),
    )
    .await;
    assert!(!done.error);
    text(&done).to_string()
}

#[tokio::test]
async fn a_binary_page_becomes_one_line() {
    let blob = garbage(7, 3000);
    let shown = page(&blob, 1).await;
    assert!(
        shown.starts_with("Binary output, ") && shown.ends_with(" bytes, not shown.\n"),
        "{shown:?}"
    );
    assert!(!shown.contains('\u{FFFD}') && !shown.contains('\0'));
    assert_eq!(shown, page(&blob, 1).await, "同一页读两次一样");
}

#[tokio::test]
async fn text_pages_are_unchanged() {
    let log = "\x1b[1;32mok\x1b[0m\tcompiled 编译 🎉\r[###  ] 50%\n".repeat(50);
    assert_eq!(page(&log, 1).await, log, "一个字节不动");
}

#[tokio::test]
async fn text_around_a_binary_blob_stays_readable() {
    let head: String = (1..=100).map(|n| format!("before {n}\n")).collect();
    let tail: String = (1..=100).map(|n| format!("after {n}\n")).collect();
    // 前面的文本和这一截挤不进一页：读得出几页，位置照旧。
    let output = format!("{head}{}\n{tail}", garbage(9, 60_000));
    let first = page(&output, 1).await;
    assert!(first.starts_with(&head), "前面的文本照旧：{first:.200}");
    assert!(first.contains(" bytes, not shown.\n"));
    assert!(!first.contains('\u{FFFD}'));
    let next: u64 = first
        .rsplit_once("Next: offset=")
        .and_then(|(_, rest)| rest.strip_suffix(".)\n"))
        .expect("还有下一页")
        .parse()
        .expect("是行号");
    let mut offset = next;
    let mut last = String::new();
    for _ in 0..20 {
        last = page(&output, offset).await;
        match last
            .rsplit_once("Next: offset=")
            .and_then(|(_, rest)| rest.strip_suffix(".)\n"))
        {
            Some(more) => offset = more.parse().expect("是行号"),
            None => break,
        }
    }
    assert!(last.ends_with(&tail), "后面的文本照旧：{last:.200}");
    assert!(!last.contains('\u{FFFD}'));
}
