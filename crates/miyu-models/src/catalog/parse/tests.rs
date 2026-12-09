//! 一遍读完（施工 LW-39）：边取边读和整段读出来的一样，和改以前的读法一字不差；同一家写两遍、底下断了、后面跟着别的字的。

use std::io::Read as _;

use serde_json::json;
use sha2::Digest as _;

use super::super::{Catalog, Read};
use crate::test_support::TRIMMED;

/// 一次只交几个字节的底：像网络上一块块来的那样。
struct Trickle<'a> {
    left: &'a [u8],
    step: usize,
}

impl std::io::Read for Trickle<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.step.min(out.len()).min(self.left.len());
        out[..n].copy_from_slice(&self.left[..n]);
        self.left = &self.left[n..];
        Ok(n)
    }
}

/// 边取边读：一次交 `step` 个字节。
fn streamed(text: &str, step: usize) -> Result<Read, String> {
    Catalog::read_from(Trickle {
        left: text.as_bytes(),
        step,
    })
}

/// 怪的几份：坏的模型、坏的一家、同一家写两遍（好的盖好的、坏的盖好的、好的盖坏的）。
fn odd() -> Vec<String> {
    let good = |model: &str| {
        json!({"id": "p", "models": {model: {"limit": {"context": 1000}}}}).to_string()
    };
    vec![
        json!({
            "p": {"models": {"ok": {"cost": {"input": 1}}, "bad": {"tool_call": "yes"}}},
            "q": {"env": "NOT_A_LIST", "models": {}},
            "r": 5
        })
        .to_string(),
        format!("{{\"p\": {}, \"p\": {}}}", good("first"), good("second")),
        format!("{{\"p\": {}, \"p\": 5}}", good("first")),
        format!("{{\"p\": 5, \"p\": {}}}", good("second")),
        format!(
            "{{\"p\": {{\"models\": {{\"m\": {{\"tool_call\": \"yes\"}}}}}}, \"p\": {}}}",
            good("second")
        ),
    ]
}

#[test]
fn reading_from_a_stream_matches_reading_the_text() {
    let mut texts = vec![TRIMMED.to_string()];
    texts.extend(odd());
    for text in &texts {
        let whole = Catalog::parse(text).expect("读得进");
        for step in [1, 7, 4096] {
            assert_eq!(
                streamed(text, step).expect("读得进"),
                whole,
                "一次 {step} 个字节"
            );
        }
    }
}

#[test]
fn a_provider_written_twice_counts_the_later_one() {
    // 改以前先读成一张表，后写的盖掉先写的：照旧。
    let read = |text: &str| Catalog::parse(text).expect("读得进");
    let odd = odd();
    let both = read(&odd[1]);
    assert!(both.catalog.model("p", "second").is_some());
    assert!(both.catalog.model("p", "first").is_none());
    let broken_later = read(&odd[2]);
    assert!(broken_later.catalog.provider("p").is_none());
    assert_eq!(broken_later.skipped, ["p"]);
    let broken_first = read(&odd[3]);
    assert!(broken_first.catalog.model("p", "second").is_some());
    assert!(
        broken_first.skipped.is_empty(),
        "{:?}",
        broken_first.skipped
    );
    let model_broken_first = read(&odd[4]);
    assert!(model_broken_first.skipped.is_empty());
    assert_eq!(
        read(&odd[0]).skipped,
        ["p/bad", "q", "r"],
        "照编号排，一家里照模型名排"
    );
}

/// 改以前的读法读出来的，照存法写下来（指纹 `golden`）的 SHA-256：施工 LW-39 开工前在 2e5060340 上量的。读法换了，
/// 写下来的一字不差。
const GOLDEN_TRIMMED: &str = "73bdd714bd6ef57d4cb5e07d1a266c23ca0cabf66700ff7e46f64bb577124411";

/// 同上，安装包带的那一份快照（2026-11-17 拉的）。快照换了这个数跟着变，所以只在手动对照时跑。
const GOLDEN_SNAPSHOT: &str = "52d4ae2cf762feb4d548c2bfbab70cdcc11325c1025dc95de30c2574db607c96";

/// 写成整理好的一份（指纹 `golden`）的 SHA-256。
fn digest_hash(read: &Read) -> String {
    let digest = read.catalog.digest("golden");
    let hash = sha2::Sha256::digest(digest.as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_one_pass_reading_gives_what_the_old_reading_gave() {
    let read = streamed(TRIMMED, 4096).expect("读得进");
    assert_eq!(read.skipped, ["deepseek/deepseek-broken"]);
    assert_eq!(digest_hash(&read), GOLDEN_TRIMMED);
}

/// 真的快照（9922 个模型）新旧对照：`cargo test -p miyu-models --lib -- --ignored snapshot_gives`。
#[test]
#[ignore = "对照：快照换了要重量这个数"]
fn the_one_pass_reading_of_the_snapshot_gives_what_the_old_reading_gave() {
    let text = include_str!("../../../../../resources/models/models-dev.json");
    let read = streamed(text, 64 * 1024).expect("读得进");
    assert!(read.skipped.is_empty(), "{:?}", read.skipped);
    assert_eq!(digest_hash(&read), GOLDEN_SNAPSHOT);
    assert_eq!(Catalog::parse(text).expect("读得进"), read);
}

/// 底下断了、交了坏的字节：读不了，原话接着底下的那一句。
struct Broken;

impl std::io::Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("body cut short"))
    }
}

#[test]
fn a_broken_stream_or_trailing_text_is_unreadable() {
    let error = Catalog::read_from(Trickle {
        left: b"{\"p\": {\"models\": {}}",
        step: 3,
    })
    .expect_err("没读完");
    assert!(error.starts_with("catalog not readable: "), "{error}");
    let error = Catalog::read_from(b"{\"p\": {}".chain(Broken)).expect_err("底下断了");
    assert!(error.contains("body cut short"), "{error}");
    for text in ["{} {}", "{}x", "[]", ""] {
        let error = streamed(text, 2).expect_err("读不了");
        assert!(error.starts_with("catalog not readable: "), "{error}");
        assert!(Catalog::parse(text).is_err(), "整段读的也读不了：{text}");
    }
    assert_eq!(
        streamed("{} \n", 1)
            .expect("后面的空白不算")
            .catalog
            .model_count(),
        0
    );
}
