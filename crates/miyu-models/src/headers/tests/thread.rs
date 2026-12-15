//! Responses 会话标识（施工 RCA-2）：形状是 UUIDv7，时间照种子，其余照种子加前缀的 SHA-256，同一个种子同一个值。
//!
//! 期望值照 Python 算（`hashlib.sha256(b"responses-thread:" + 种子)` 的前 10 个字节接在 48 位毫秒数后面，再设版本和变体位）。

use super::super::{FIXED_MS, responses_thread};

/// 种子是 UUIDv7 的会话编号：前 48 位照它记的毫秒数，其余照哈希，和会话编号本身不同。
#[test]
fn a_session_seed_gets_its_own_time_and_a_hashed_rest() {
    let session = "01a134bc-a180-7274-a8cd-9f7767ba6044";
    let thread = responses_thread(session);
    assert_eq!(thread, "01a134bc-a180-76f9-97be-47fffd2aeb30");
    assert_ne!(thread, session, "不把会话编号原样发出去");
    assert_eq!(responses_thread(session), thread, "同一个种子同一个值");
}

/// 不是 UUIDv7 的种子照固定的时间：版本不是 7 的、不像 UUID 的都一样。
#[test]
fn other_seeds_get_the_fixed_time() {
    let fixed = format!("{FIXED_MS:012x}");
    assert_eq!(
        responses_thread("ses-1"),
        "019b76da-a800-7e97-bdf8-0d63cf1023ca"
    );
    for seed in ["01a134bc-a180-4274-a8cd-9f7767ba6044", "ses-1", "compact"] {
        let hex = responses_thread(seed).replace('-', "");
        assert_eq!(&hex[..12], fixed, "{seed}");
    }
}

/// 每一个都是合法的 UUIDv7 文本：36 个字、小写、连字符在第 8、13、18、23 位，版本 7，变体是 RFC 4122（`10`）。不同的种子不同。
#[test]
fn every_thread_is_a_lowercase_uuid_v7_and_seeds_do_not_collide() {
    let seeds = [
        "01a134bc-a180-7274-a8cd-9f7767ba6044",
        "01a134bc-a180-7274-a8cd-9f7767ba6045",
        "ses-1",
        "ses-2",
        "",
    ];
    let threads: Vec<String> = seeds.iter().map(|seed| responses_thread(seed)).collect();
    for thread in &threads {
        assert_eq!(thread.len(), 36, "{thread}");
        for (at, c) in thread.char_indices() {
            match at {
                8 | 13 | 18 | 23 => assert_eq!(c, '-', "{thread}"),
                _ => assert!(matches!(c, '0'..='9' | 'a'..='f'), "{thread}"),
            }
        }
        assert_eq!(&thread[14..15], "7", "版本 7：{thread}");
        assert!(
            matches!(&thread[19..20], "8" | "9" | "a" | "b"),
            "变体：{thread}"
        );
    }
    for (at, thread) in threads.iter().enumerate() {
        assert!(!threads[..at].contains(thread), "{thread}");
    }
}
