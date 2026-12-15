//! 包文件边收边写盘（施工 DL-4 C2）：收录拿包文件走 `save` 不走 `get`（假网络的 `get` 拿 `.miyu` 报错，别的测试都照它跑）；
//! 超了上限的半截文件删掉、这个包不进索引、别的照收；下下来的和 GitHub 给的 `digest` 对不上的不收。

use std::path::Path;

use super::*;

/// 包文件的上限只有 `limit` 字节的网络，记下写过哪些文件。
struct Small<'a> {
    net: &'a Net,
    limit: u64,
    written: std::cell::RefCell<Vec<std::path::PathBuf>>,
}

impl Fetch for Small<'_> {
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        self.net.get(url, limit)
    }

    fn save(&self, url: &str, limit: u64, to: &Path) -> Result<Saved, String> {
        self.written.borrow_mut().push(to.to_path_buf());
        self.net.save(url, limit.min(self.limit), to)
    }
}

#[test]
fn a_file_over_the_limit_is_removed_and_left_out_and_the_rest_are_collected() {
    let scratch = Scratch::new();
    let mut net = Net::default();
    let small = package(scratch.path(), "small", "1.0", "", None);
    let mut big = package(scratch.path(), "big", "1.0", "", None);
    let limit = small.1.len().max(1000) as u64;
    // 打包是压过的：往后补一截不可压的字节撑大（读不读得成无所谓，先超上限）。
    big.1.extend((0..limit).map(|n| (n * 7919 % 251) as u8));
    net.release("miyu-agent/small", &[small]);
    net.release("miyu-agent/big", &[big]);
    let fetch = Small {
        net: &net,
        limit,
        written: std::cell::RefCell::default(),
    };
    let got = collect(
        &rules(&["miyu-agent/small", "miyu-agent/big"]),
        &fetch,
        API,
        &scratch_dir(&scratch),
        "2026-12-15T03:00:00Z",
    );
    let ids: Vec<&str> = got.index.packages.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["small"], "{:?}", got.notes);
    assert!(
        got.notes
            .iter()
            .any(|note| note.starts_with("miyu-agent/big: skipped") && note.contains("over")),
        "{:?}",
        got.notes
    );
    assert_eq!(fetch.written.borrow().len(), 2);
    assert!(
        fetch.written.borrow().iter().all(|file| !file.exists()),
        "半截文件、解包用的都删了"
    );
}

#[test]
fn a_download_that_does_not_match_the_release_digest_is_left_out() {
    let scratch = Scratch::new();
    let mut net = Net::default();
    let (name, bytes) = package(scratch.path(), "memes", "1.0", "", None);
    let url = format!("https://github.example.invalid/miyu-agent/memes/{name}");
    net.0.insert(url.clone(), bytes);
    net.0.insert(
        format!("{API}/repos/miyu-agent/memes/releases/latest"),
        serde_json::to_vec(&serde_json::json!({"assets": [{
            "name": name, "browser_download_url": url, "digest": format!("sha256:{}", "0".repeat(64)),
        }]}))
        .expect("写得成"),
    );
    let got = collect(
        &rules(&["miyu-agent/memes"]),
        &net,
        API,
        &scratch_dir(&scratch),
        "2026-12-15T03:00:00Z",
    );
    assert!(got.index.packages.is_empty(), "{:?}", got.notes);
    assert!(
        got.notes
            .iter()
            .any(|note| note.contains("do not match the release digest")),
        "{:?}",
        got.notes
    );
}
