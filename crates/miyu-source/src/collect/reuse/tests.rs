//! 沿用上一趟收的（施工 DL-4）：网络换成会记账的内存表。第二趟没变的一个都不下、条目和第一趟逐字节相同；文件换了（哈希、
//! 标识变了）的重下；上一份缺了、坏了、收录程序换了的全下；拉黑的不因为沿用留下，官方的照这一趟重判；图标对不上的重下。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use miyu_config::package::Target;
use sha2::{Digest, Sha256};

use super::super::{Collected, Fetch, Rules, Saved, Source, collect_from, hex};
use super::{Previous, Record};
use crate::index::Blocked;
use crate::test_support::{Scratch, package, put};

const API: &str = "https://api.example.invalid";

/// 内存里的网络：地址到字节，记下每次拿了哪个地址。
#[derive(Default)]
struct Net {
    routes: BTreeMap<String, Vec<u8>>,
    asked: RefCell<Vec<String>>,
}

impl Fetch for Net {
    fn get(&self, url: &str, _limit: u64) -> Result<Vec<u8>, String> {
        self.asked.borrow_mut().push(url.to_string());
        if url.ends_with(".miyu") {
            return Err(format!("{url}: a package file read into memory"));
        }
        self.routes
            .get(url)
            .cloned()
            .ok_or_else(|| format!("{url}: 404"))
    }

    fn save(&self, url: &str, limit: u64, to: &Path) -> Result<Saved, String> {
        self.asked.borrow_mut().push(url.to_string());
        let bytes = self.routes.get(url).ok_or_else(|| format!("{url}: 404"))?;
        crate::collect::save(&mut bytes.as_slice(), limit, to)
    }
}

/// 一个包文件在发布页上的样子：名字、字节、资产编号、改过的时刻、带不带 `digest`。
struct Upload {
    name: String,
    bytes: Vec<u8>,
    id: u64,
    updated_at: &'static str,
    digest: bool,
}

fn upload((name, bytes): (String, Vec<u8>), id: u64) -> Upload {
    Upload {
        name,
        bytes,
        id,
        updated_at: "2026-12-01T00:00:00Z",
        digest: true,
    }
}

impl Net {
    /// 仓库 `repo` 最新的 Release 换成这几个文件。
    fn release(&mut self, repo: &str, uploads: &[Upload]) {
        let assets: Vec<serde_json::Value> = uploads
            .iter()
            .map(|one| {
                let url = format!("https://github.example.invalid/{repo}/{}", one.name);
                self.routes.insert(url.clone(), one.bytes.clone());
                let mut asset = serde_json::json!({
                    "name": one.name, "browser_download_url": url, "id": one.id,
                    "size": one.bytes.len(), "updated_at": one.updated_at,
                });
                // 2025 年以前传的资产 `digest` 是 null。
                asset["digest"] = if one.digest {
                    serde_json::json!(format!("sha256:{}", hex(&Sha256::digest(&one.bytes))))
                } else {
                    serde_json::Value::Null
                };
                asset
            })
            .collect();
        self.routes.insert(
            format!("{API}/repos/{repo}/releases/latest"),
            serde_json::to_vec(&serde_json::json!({"assets": assets})).expect("写得成"),
        );
    }

    /// 拿过几次包文件（不算问 API 的）。
    fn files_fetched(&self) -> usize {
        let asked = self.asked.borrow();
        asked.iter().filter(|url| url.ends_with(".miyu")).count()
    }
}

/// 一个带图标的包。
fn with_logo(root: &Path, id: &str) -> (String, Vec<u8>) {
    let root = root.join("logo-src");
    let folder = root.join("src").join(format!("{id}-1.0.0-any")).join(id);
    put(
        &folder,
        "art/logo.png",
        b"\x89PNG\r\n\x1a\nnot really drawn",
    );
    package(&root, id, "1.0.0", "logo = \"art/logo.png\"\n", None)
}

/// 三个仓库：带图标的 `memes`、分系统两个文件的 `onebot`、没有 `digest` 的 `dice`。
fn three(scratch: &Path) -> Net {
    let mut net = Net::default();
    net.release(
        "miyu-agent/memes",
        &[upload(with_logo(scratch, "memes"), 1)],
    );
    let more = "targets = [\"linux-x86_64\", \"macos-aarch64\"]\n";
    let mac = package(scratch, "onebot", "0.2.0", more, Some(Target::MacosAarch64));
    let linux = package(scratch, "onebot", "0.2.0", more, Some(Target::LinuxX86_64));
    net.release("miyu-agent/onebot", &[upload(mac, 2), upload(linux, 3)]);
    let dice = Upload {
        digest: false,
        ..upload(package(scratch, "dice", "0.1.0", "", None), 4)
    };
    net.release("someone/dice", &[dice]);
    net
}

fn rules() -> Rules {
    Rules {
        sources: vec![Source::Official],
        official: ["miyu-agent/memes", "miyu-agent/onebot", "someone/dice"]
            .map(str::to_string)
            .to_vec(),
        ..Rules::default()
    }
}

fn work(scratch: &Scratch, name: &str) -> PathBuf {
    let dir = scratch.path().join(name);
    std::fs::create_dir_all(&dir).expect("建得了");
    dir
}

/// 收一趟：有上一趟 `last` 的照它沿用（收录程序是 `collector`），交回收成的和这一趟拿了几次包文件。上一趟的图标照 Actions
/// 取上一份那样放进 `site`。
fn run(
    net: &Net,
    rules: &Rules,
    scratch: &Scratch,
    last: Option<(&Collected, &str)>,
    collector: &str,
) -> (Collected, usize) {
    let site = work(scratch, "site");
    let before = net.files_fetched();
    let record = last.map(|(last, was)| {
        for (path, bytes) in &last.logos {
            put(&site, path, bytes);
        }
        Record {
            collector: Some(was.to_string()),
            ..last.record.clone()
        }
    });
    let previous = last
        .zip(record.as_ref())
        .map(|((last, _), record)| Previous {
            index: &last.index,
            record,
            logos: &site,
            collector: Some(collector),
        });
    let got = collect_from(
        rules,
        net,
        API,
        &work(scratch, "work"),
        "2026-12-15T00:00:00Z",
        previous.as_ref(),
    );
    (got, net.files_fetched() - before)
}

#[test]
fn a_second_run_downloads_nothing_and_writes_the_same_entries() {
    let scratch = Scratch::new();
    let net = three(scratch.path());
    let (first, fetched) = run(&net, &rules(), &scratch, None, "c1");
    assert_eq!(first.index.packages.len(), 3, "{:?}", first.notes);
    assert_eq!(fetched, 4);
    assert_eq!(first.counts.downloaded, 4);
    assert_eq!(first.record.files.len(), 4, "收了的每个包文件都记下");
    let (second, fetched) = run(&net, &rules(), &scratch, Some((&first, "c1")), "c1");
    assert_eq!(fetched, 0, "{:?}", second.notes);
    assert_eq!((second.counts.downloaded, second.counts.reused), (0, 4));
    assert_eq!(
        serde_json::to_string_pretty(&second.index).expect("写得成"),
        serde_json::to_string_pretty(&first.index).expect("写得成"),
        "沿用的条目和下载读成的逐字节相同"
    );
    assert_eq!(second.logos, first.logos, "沿用的图标照样发");
    assert_eq!(second.record, first.record);
    assert_eq!(second.names, first.names);
}

#[test]
fn a_changed_file_is_downloaded_again() {
    let scratch = Scratch::new();
    let mut net = three(scratch.path());
    let (first, _) = run(&net, &rules(), &scratch, None, "c1");
    // 同名重传：内容变了，`digest` 跟着变。
    let rebuilt = package(scratch.path(), "memes", "1.0.0", "icon = \"cat\"\n", None);
    net.release("miyu-agent/memes", &[upload(rebuilt, 1)]);
    // 没有 `digest` 的：资产编号、改过的时刻变了（删了重传）。
    let dice = Upload {
        digest: false,
        updated_at: "2026-12-14T00:00:00Z",
        ..upload(package(scratch.path(), "dice", "0.1.0", "", None), 9)
    };
    net.release("someone/dice", &[dice]);
    let (second, fetched) = run(&net, &rules(), &scratch, Some((&first, "c1")), "c1");
    assert_eq!(fetched, 2, "{:?}", second.notes);
    assert_eq!((second.counts.downloaded, second.counts.reused), (2, 2));
    let memes = second.index.entry("memes").expect("收了");
    assert_eq!(memes.icon.as_deref(), Some("cat"), "照新文件读");
    assert_eq!(
        second
            .record
            .files
            .values()
            .filter(|mark| mark.id == 9)
            .count(),
        1
    );
}

#[test]
fn only_the_same_size_and_hash_count_as_unchanged() {
    let scratch = Scratch::new();
    let mut net = three(scratch.path());
    let (first, _) = run(&net, &rules(), &scratch, None, "c1");
    // 字节一样、`digest` 写成别的算法的：认不出来，重下。
    let memes = net.routes[&first.index.entry("memes").expect("在").files[0].url].clone();
    let mut release: serde_json::Value = serde_json::from_slice(
        &net.routes[&format!("{API}/repos/miyu-agent/memes/releases/latest")],
    )
    .expect("读得成");
    release["assets"][0]["digest"] =
        serde_json::json!(format!("sha512:{}", hex(&Sha256::digest(&memes))));
    net.routes.insert(
        format!("{API}/repos/miyu-agent/memes/releases/latest"),
        serde_json::to_vec(&release).expect("写得成"),
    );
    let (second, fetched) = run(&net, &rules(), &scratch, Some((&first, "c1")), "c1");
    assert_eq!(fetched, 1, "{:?}", second.notes);
    // 大小没变、字节变了一个：`digest` 跟着变，重下。
    let mut flipped = memes;
    let last = flipped.len() - 1;
    flipped[last] ^= 1;
    let name = first.index.entry("memes").expect("在").files[0]
        .url
        .rsplit('/')
        .next()
        .expect("有名字")
        .to_string();
    net.release("miyu-agent/memes", &[upload((name, flipped), 1)]);
    // 没有 `digest` 的：只有资产编号变了（删了重传、时刻碰巧一样）。
    let dice = Upload {
        digest: false,
        ..upload(package(scratch.path(), "dice", "0.1.0", "", None), 5)
    };
    net.release("someone/dice", &[dice]);
    let (_, fetched) = run(&net, &rules(), &scratch, Some((&first, "c1")), "c1");
    assert_eq!(fetched, 2);
}

#[test]
fn everything_is_downloaded_without_a_usable_last_run() {
    let scratch = Scratch::new();
    let net = three(scratch.path());
    let (first, _) = run(&net, &rules(), &scratch, None, "c1");
    // 收录程序换了。
    let (changed, fetched) = run(&net, &rules(), &scratch, Some((&first, "c1")), "c2");
    assert_eq!(fetched, 4);
    assert!(
        changed
            .notes
            .iter()
            .any(|note| note.contains("collector changed"))
    );
    assert_eq!(changed.index, first.index);
    // 上一份 `collect.json` 读不成、版本不认得。
    assert_eq!(Record::parse(b"{not json"), None);
    assert_eq!(Record::parse(br#"{"version": 2, "files": {}}"#), None);
    assert!(Record::parse(br#"{"version": 1}"#).is_some());
    // 上一份索引里没有这几条（上一份是空的）。
    let empty = Collected {
        index: crate::index::Index {
            packages: Vec::new(),
            ..first.index.clone()
        },
        ..first.clone()
    };
    let (_, fetched) = run(&net, &rules(), &scratch, Some((&empty, "c1")), "c1");
    assert_eq!(fetched, 4);
}

#[test]
fn a_missing_logo_or_a_missing_file_means_downloading_again() {
    let scratch = Scratch::new();
    let mut net = three(scratch.path());
    let (first, _) = run(&net, &rules(), &scratch, None, "c1");
    // 图标取不到（这里换了一个字节，大小一样、哈希对不上）。
    let mut broken = first.clone();
    for bytes in broken.logos.values_mut() {
        bytes[9] ^= 1;
    }
    let (_, fetched) = run(&net, &rules(), &scratch, Some((&broken, "c1")), "c1");
    assert_eq!(fetched, 1, "只有带图标的 memes 重下");
    // 分系统的少传了一个：条目里的文件不全在了，重下。
    let more = "targets = [\"linux-x86_64\", \"macos-aarch64\"]\n";
    let linux = package(
        scratch.path(),
        "onebot",
        "0.2.0",
        more,
        Some(Target::LinuxX86_64),
    );
    net.release("miyu-agent/onebot", &[upload(linux, 3)]);
    let (_, fetched) = run(&net, &rules(), &scratch, Some((&first, "c1")), "c1");
    assert_eq!(fetched, 1);
}

#[test]
fn rules_are_judged_again_for_reused_entries() {
    let scratch = Scratch::new();
    let net = three(scratch.path());
    let (first, _) = run(&net, &rules(), &scratch, None, "c1");
    let mut later = rules();
    later.blocked = vec![
        Blocked {
            id: Some("memes".to_string()),
            origin: None,
            reason: "bad".to_string(),
        },
        Blocked {
            id: None,
            origin: Some("github.com/someone/dice".to_string()),
            reason: "worse".to_string(),
        },
    ];
    later.official.retain(|repo| repo != "miyu-agent/onebot");
    later
        .sources
        .push(Source::Topic("miyu-package".to_string()));
    let mut net = net;
    net.routes.insert(
        format!("{API}/search/repositories?q=topic:miyu-package&per_page=100&page=1"),
        br#"{"total_count": 1, "items": [{"full_name": "miyu-agent/onebot"}]}"#.to_vec(),
    );
    let asked_before = net.asked.borrow().len();
    let (second, fetched) = run(&net, &later, &scratch, Some((&first, "c1")), "c1");
    assert_eq!(fetched, 0, "{:?}", second.notes);
    let ids: Vec<&str> = second
        .index
        .packages
        .iter()
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(
        ids,
        ["onebot"],
        "照编号、照来源拉黑的都不留：{:?}",
        second.notes
    );
    assert!(
        !second.index.packages[0].official,
        "不在 official.toml 里了：社区的"
    );
    assert!(
        !net.asked
            .borrow()
            .iter()
            .skip(asked_before)
            .any(|url| url.contains("someone/dice/releases")),
        "拉黑的来源仓库连 Release 都不问"
    );
    assert!(second.logos.is_empty(), "拉黑的不发图标");
}
