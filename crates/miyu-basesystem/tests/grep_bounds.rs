//! `grep` 的两个上限（施工 AUD-9，内存审计 M-14、M-15）：一行只搜开头 1 MiB；带出来的行也算进收够就停。量内存的在
//! `grep_memory.rs`。

use crate::support::{Site, native};

/// 照新的在前写出来的几行：`rows` 里的路径是相对工作目录、用 `/` 写的。
fn listed(rows: &[&str]) -> String {
    rows.iter()
        .map(|row| format!("{}\n", native(row)))
        .collect()
}

#[tokio::test]
async fn a_line_past_one_mebibyte_is_searched_only_in_its_head() {
    // 施工 AUD-9（内存审计 M-14）：一行只读开头 1 MiB，前面那一截里的找得到，后面的找不到；下一行照常、行号照数。
    let site = Site::new();
    let mut text = b"early ".to_vec();
    text.extend(std::iter::repeat_n(b'a', 2 << 20));
    text.extend_from_slice(b" late\nnext late\n");
    site.file("work/big.txt", &text);
    let call = |pattern: &str| {
        site.call(
            "grep",
            serde_json::json!({"pattern": pattern, "output_mode": "content"}),
        )
    };
    let (_, early) = call("early").await;
    assert!(early.starts_with("big.txt:1:early aaa"), "{early}");
    assert_eq!(
        call("late").await,
        (false, listed(&["big.txt:2:next late"]))
    );
}

#[tokio::test]
async fn huge_context_stops_at_what_can_be_shown() {
    // 施工 AUD-9（内存审计 M-15）：带出来的行也算进收够就停，收满了说后面还有、从哪接。
    let site = Site::new();
    let text: String = (1..=20_000)
        .map(|k| match k {
            5000 | 15_000 => format!("hit {k}\n"),
            _ => format!("{k:063}\n"),
        })
        .collect();
    site.file("work/log.txt", text.as_bytes());
    let (error, shown) = site
        .call(
            "grep",
            serde_json::json!({"pattern": "hit", "output_mode": "content", "context": 10_000, "head_limit": 0}),
        )
        .await;
    assert!(!error);
    assert!(shown.len() <= 70 * 1024, "{}", shown.len());
    assert!(
        shown.contains(&native("log.txt:5000:hit 5000\n")),
        "第一处在"
    );
    assert!(
        shown.ends_with("(Matches 1-1, more remain. Next: offset=1.)\n"),
        "{}",
        &shown[shown.len() - 80..]
    );
    // 接着翻：跳过的那一处只数不留，第二处照样带着它的前文。
    let (_, next) = site
        .call(
            "grep",
            serde_json::json!({"pattern": "hit", "output_mode": "content", "context": 10_000, "offset": 1}),
        )
        .await;
    assert!(
        next.contains(&native("log.txt:15000:hit 15000\n")),
        "第二处在"
    );
    assert!(next.contains(&native("log.txt-14999-")), "带着前文");
}

#[tokio::test]
async fn long_lines_that_overflow_the_context_buffer_are_searched_again_line_by_line() {
    // 施工 AUD-9：前文 5000 行、一行 2000 字节，库的缓冲要 10 MB，过了 8 MiB 的上限；换成一行一行交再搜一遍，照样找得到、
    // 带着前文。
    let site = Site::new();
    let filler = "y".repeat(1999);
    let text: String = (1..=6000)
        .map(|k| match k {
            5000 => "hit\n".to_string(),
            _ => format!("{filler}\n"),
        })
        .collect();
    site.file("work/wide.txt", text.as_bytes());
    let (error, shown) = site
        .call(
            "grep",
            serde_json::json!({"pattern": "hit", "output_mode": "content", "context": 10_000}),
        )
        .await;
    assert!(!error);
    assert!(
        shown.contains(&native("wide.txt:5000:hit\n")),
        "{}",
        &shown[..shown.len().min(200)]
    );
    assert!(shown.contains(&native("wide.txt-4999-yyy")), "带着前文");
}
