//! 内存审计（2026-12-03）的 M-14、M-15（施工 AUD-9）：
//!
//! - M-14：`grep` 碰到很长的一行，搜的那一套库整行读进缓冲、按倍数扩大。512 MB 的一行，核心的峰值 1279 MB。
//! - M-15：带前后行时，带出来的行不算进「收够就停」。1 GiB 的日志、167 处匹配、`context` 10000，核心的峰值 416 MB，给她看的
//!   只有 64 KiB。
//!
//! 期望：搜一次用的内存和一行多长、前后带多少行无关（这里拿 64 MiB 的文件、放宽到 16 MiB 量）。修之前这两条是红的。
//!
//! 量的是整个进程的峰值常驻内存（Linux 的 `/proc/self/status` 里的 `VmHWM`，量之前写 `/proc/self/clear_refs` 清零），所以
//! 自己一个测试程序（AGENTS.md「测试」），只有一个测试、两种情况先后量，只在 Linux 上跑。
#![cfg(target_os = "linux")]

mod support;

use std::io::Write;

use support::Site;

/// `/proc/self/status` 里一项的字节数。
fn status(key: &str) -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("读得了");
    status
        .lines()
        .find_map(|line| line.strip_prefix(key))
        .and_then(|rest| {
            rest.trim()
                .trim_end_matches("kB")
                .trim()
                .parse::<usize>()
                .ok()
        })
        .expect("有这一项")
        * 1024
}

/// 文件多大。
const SIZE: usize = 64 * 1024 * 1024;
/// 搜一次最多该用多少内存：远大于给她看的 64 KiB、一行读进来的上限 1 MiB，远小于文件。
const BUDGET: usize = 16 * 1024 * 1024;

/// 在场地的 `work/` 里写一份文件：`piece(第几片)` 一片片写到 [`SIZE`]，不在内存里攒整份。
fn written(site: &Site, name: &str, mut piece: impl FnMut(usize) -> Vec<u8>) {
    let mut file = std::fs::File::create(site.0.join("work").join(name)).expect("建得了");
    let mut left = SIZE;
    let mut at = 0;
    while left > 0 {
        let bytes = piece(at);
        let n = left.min(bytes.len());
        file.write_all(&bytes[..n]).expect("写得进");
        left -= n;
        at += 1;
    }
}

/// 照 `args` 调一次 `grep`，交回出没出错、交给她的字、量到的最多多分出去多少。
async fn peak_of(site: &Site, args: serde_json::Value) -> (bool, String, usize) {
    std::fs::write("/proc/self/clear_refs", "5").expect("清得了峰值");
    let before = status("VmRSS:");
    let (error, text) = site.call("grep", args).await;
    (error, text, status("VmHWM:").saturating_sub(before))
}

/// 两种情况量的是同一个进程，不能同时跑：放在一个测试里先后量。
#[tokio::test]
async fn a_search_takes_memory_bounded_by_neither_line_length_nor_context() {
    one_very_long_line_is_not_read_whole().await;
    context_lines_count_toward_what_is_collected().await;
}

async fn one_very_long_line_is_not_read_whole() {
    let site = Site::new();
    // 一份没有换行的文本，开头就有要找的字。
    let block = b"lorem ipsum dolor sit amet ".repeat(4096);
    written(&site, "one-line.txt", |_| block.clone());
    let mut problems = Vec::new();
    // 每种输出交回的字里该有的。
    for (mode, expected) in [
        ("files_with_matches", "one-line.txt"),
        ("content", "1:lorem ipsum"),
        ("count", ":1"),
    ] {
        let args =
            serde_json::json!({"pattern": "lorem", "path": "one-line.txt", "output_mode": mode});
        let (error, text, peak) = peak_of(&site, args).await;
        if error || !text.contains(expected) || peak > BUDGET {
            problems.push(format!(
                "{mode}：出错 {error}，最多分出去 {} MiB（该在 {} MiB 以内），交回 {} 字节",
                peak >> 20,
                BUDGET >> 20,
                text.len()
            ));
        }
    }
    drop(std::fs::remove_dir_all(&site.0));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

async fn context_lines_count_toward_what_is_collected() {
    let site = Site::new();
    // 一行 64 字节，一百万行；每五万行有一行 `INFO`，一共 20 处。
    written(&site, "log.txt", |at| {
        let mark = if at % 50_000 == 0 { "INFO" } else { "info" };
        format!("{at:058} {mark}\n").into_bytes()
    });
    // 一行 4 KiB，一万六千行；每五千行有一行 `INFO`：前文一万行装不下库的缓冲，一行一行再搜一遍。
    let wide = "w".repeat(4090);
    written(&site, "wide.txt", |at| {
        let mark = if at % 5000 == 4999 { "INFO" } else { "info" };
        format!("{mark} {wide}\n").into_bytes()
    });
    let mut problems = Vec::new();
    for name in ["log.txt", "wide.txt"] {
        let args = serde_json::json!({
            "pattern": "INFO",
            "path": name,
            "output_mode": "content",
            "context": 10_000,
            "head_limit": 0,
        });
        let (error, text, peak) = peak_of(&site, args).await;
        if error || !text.contains(":INFO") && !text.contains(" INFO\n") || peak > BUDGET {
            problems.push(format!(
                "{name}，context 10000：出错 {error}，最多分出去 {} MiB（该在 {} MiB 以内），交回 {} 字节",
                peak >> 20,
                BUDGET >> 20,
                text.len()
            ));
        }
    }
    drop(std::fs::remove_dir_all(&site.0));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
