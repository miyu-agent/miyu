//! 元数据文件（施工 DL-4 D）：官方仓库有元数据的一个包文件都不下、条目和现读的逐字节相同；社区的照旧下一次、和元数据比，
//! 对不上的不收；元数据的各种坏法退回下载现读；读法版本守着；文档里写的文件名和代码对得上。

use std::cell::Cell;
use std::path::{Path, PathBuf};

use miyu_config::package::Target;
use sha2::{Digest, Sha256};

use super::*;
use crate::collect::{Collected, Rules, Saved, Source, collect, hex};
use crate::test_support::{Net, Scratch, package, put};

const API: &str = "https://api.example.invalid";

/// 数着下了几个包文件的网络。
struct Counting<'a> {
    net: &'a Net,
    saved: Cell<usize>,
}

impl Fetch for Counting<'_> {
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, String> {
        self.net.get(url, limit)
    }

    fn save(&self, url: &str, limit: u64, to: &Path) -> Result<Saved, String> {
        self.saved.set(self.saved.get() + 1);
        self.net.save(url, limit, to)
    }
}

/// 一个包文件和打包时写的元数据。
struct Packed {
    name: String,
    bytes: Vec<u8>,
    meta: Vec<u8>,
}

/// 照打包那样打好、写元数据。
fn packed(scratch: &Path, (name, bytes): (String, Vec<u8>)) -> Packed {
    let dir = scratch.join("packed");
    std::fs::create_dir_all(&dir).expect("建得了");
    let file = dir.join(&name);
    std::fs::write(&file, &bytes).expect("写得进");
    let place = scratch.join("describe").join(&name);
    let written = write(&file, &place).expect("写得成元数据");
    assert_eq!(written, dir.join(file_name(&name)));
    Packed {
        meta: std::fs::read(written).expect("在"),
        name,
        bytes,
    }
}

/// 仓库 `repo` 最新的 Release：这几个包文件（带 `digest`、大小），带不带元数据。
fn release(net: &mut Net, repo: &str, files: &[&Packed], with_meta: bool) {
    let mut assets = Vec::new();
    for one in files {
        let url = format!("https://github.example.invalid/{repo}/{}", one.name);
        net.0.insert(url.clone(), one.bytes.clone());
        assets.push(serde_json::json!({
            "name": one.name, "browser_download_url": url, "size": one.bytes.len(),
            "digest": format!("sha256:{}", hex(&Sha256::digest(&one.bytes))),
        }));
        if with_meta {
            let name = file_name(&one.name);
            let url = format!("https://github.example.invalid/{repo}/{name}");
            net.0.insert(url.clone(), one.meta.clone());
            assets.push(serde_json::json!({
                "name": name, "browser_download_url": url, "size": one.meta.len(),
                "digest": format!("sha256:{}", hex(&Sha256::digest(&one.meta))),
            }));
        }
    }
    net.0.insert(
        format!("{API}/repos/{repo}/releases/latest"),
        serde_json::to_vec(&serde_json::json!({"assets": assets})).expect("写得成"),
    );
}

/// 三个包：带图标的 `memes`、分系统两个文件的 `onebot`、带能力的扩展 `dice`。
fn three(scratch: &Path) -> Vec<Packed> {
    let root = scratch.join("logo-src");
    let folder = root.join("src").join("memes-1.0.0-any").join("memes");
    put(
        &folder,
        "art/logo.png",
        b"\x89PNG\r\n\x1a\nnot really drawn",
    );
    let memes = package(&root, "memes", "1.0.0", "logo = \"art/logo.png\"\n", None);
    let more = "targets = [\"linux-x86_64\", \"macos-aarch64\"]\n";
    let mac = package(scratch, "onebot", "0.2.0", more, Some(Target::MacosAarch64));
    let linux = package(scratch, "onebot", "0.2.0", more, Some(Target::LinuxX86_64));
    let dice = package(
        scratch,
        "dice",
        "0.1.0",
        "protocol = [1, 1]\n\n[command]\nname = \"dice\"\nprogram = \"dice\"\nabout = { en = \"Dice\" }\n\n[process]\ncapabilities = [\"commands\"]\n",
        None,
    );
    [memes, mac, linux, dice]
        .into_iter()
        .map(|one| packed(scratch, one))
        .collect()
}

fn official(repos: &[&str]) -> Rules {
    Rules {
        sources: vec![Source::Official],
        official: repos.iter().map(|repo| (*repo).to_string()).collect(),
        ..Rules::default()
    }
}

fn work(scratch: &Scratch) -> PathBuf {
    let dir = scratch.path().join("work");
    std::fs::create_dir_all(&dir).expect("建得了");
    dir
}

/// 收一趟，交回收成的和下了几个包文件。
fn run(net: &Net, rules: &Rules, scratch: &Scratch) -> (Collected, usize) {
    let fetch = Counting {
        net,
        saved: Cell::new(0),
    };
    let got = collect(rules, &fetch, API, &work(scratch), "2026-12-15T00:00:00Z");
    (got, fetch.saved.get())
}

/// 把三个包按 memes、onebot、dice 放进三个仓库。
fn place(net: &mut Net, files: &[Packed], with_meta: bool) {
    release(net, "miyu-agent/memes", &[&files[0]], with_meta);
    release(net, "miyu-agent/onebot", &[&files[1], &files[2]], with_meta);
    release(net, "miyu-agent/dice", &[&files[3]], with_meta);
}

const REPOS: [&str; 3] = ["miyu-agent/memes", "miyu-agent/onebot", "miyu-agent/dice"];

#[test]
fn official_packages_with_metadata_are_not_downloaded_and_come_out_the_same() {
    let scratch = Scratch::new();
    let files = three(scratch.path());
    let mut net = Net::default();
    place(&mut net, &files, false);
    let (read, saved) = run(&net, &official(&REPOS), &scratch);
    assert_eq!(read.index.packages.len(), 3, "{:?}", read.notes);
    assert_eq!(saved, 4);
    place(&mut net, &files, true);
    let (got, saved) = run(&net, &official(&REPOS), &scratch);
    assert_eq!(saved, 0, "{:?}", got.notes);
    assert_eq!((got.counts.downloaded, got.counts.metadata), (0, 4));
    assert_eq!(
        serde_json::to_string_pretty(&got.index).expect("写得成"),
        serde_json::to_string_pretty(&read.index).expect("写得成"),
        "照元数据写的条目和下载现读的逐字节相同"
    );
    assert_eq!(got.logos, read.logos);
    assert_eq!(got.record, read.record);
    assert_eq!(
        read.index.entry("dice").expect("在").capabilities,
        ["commands"]
    );
}

/// 改一份元数据：照 JSON 改。
fn tampered(meta: &[u8], change: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
    let mut value: serde_json::Value = serde_json::from_slice(meta).expect("读得成");
    change(&mut value);
    serde_json::to_vec(&value).expect("写得成")
}

#[test]
fn broken_metadata_falls_back_to_downloading_the_package_file() {
    let scratch = Scratch::new();
    let files = three(scratch.path());
    let dice = &files[3];
    let broken: Vec<(&str, Vec<u8>)> = vec![
        ("unreadable", b"{not json".to_vec()),
        (
            "another reader",
            tampered(&dice.meta, |v| v["reads"] = (READS + 1).into()),
        ),
        (
            "another hash",
            tampered(&dice.meta, |v| v["sha256"] = "0".repeat(64).into()),
        ),
        (
            "another size",
            tampered(&dice.meta, |v| v["size"] = 1.into()),
        ),
        (
            "another name",
            tampered(&dice.meta, |v| v["entry"]["version"] = "0.2.0".into()),
        ),
        (
            "a reserved id",
            tampered(&dice.meta, |v| v["entry"]["id"] = "packages".into()),
        ),
        (
            "a stray logo",
            tampered(&dice.meta, |v| v["logo"] = "iVBORw0KGgo=".into()),
        ),
    ];
    for (why, meta) in broken {
        let mut net = Net::default();
        let one = Packed {
            meta,
            name: dice.name.clone(),
            bytes: dice.bytes.clone(),
        };
        release(&mut net, "miyu-agent/dice", &[&one], true);
        let (got, saved) = run(&net, &official(&["miyu-agent/dice"]), &scratch);
        assert_eq!(saved, 1, "{why}：退回下载现读，{:?}", got.notes);
        assert_eq!(got.index.packages.len(), 1, "{why}：{:?}", got.notes);
        assert!(
            got.notes
                .iter()
                .any(|note| note.contains("downloading the package file")),
            "{why}：记一笔，{:?}",
            got.notes
        );
    }
    // GitHub 没给 `digest`：认不出元数据说的是不是这个文件。
    let mut net = Net::default();
    release(&mut net, "miyu-agent/dice", &[dice], true);
    let key = format!("{API}/repos/miyu-agent/dice/releases/latest");
    let without = tampered(&net.0[&key], |v| {
        v["assets"][0]["digest"] = serde_json::Value::Null
    });
    net.0.insert(key, without);
    let (got, saved) = run(&net, &official(&["miyu-agent/dice"]), &scratch);
    assert_eq!(saved, 1, "{:?}", got.notes);
    // 没有元数据文件的照旧下载，不记一笔。
    let mut net = Net::default();
    release(&mut net, "miyu-agent/dice", &[dice], false);
    let (got, saved) = run(&net, &official(&["miyu-agent/dice"]), &scratch);
    assert_eq!(saved, 1);
    assert!(!got.notes.iter().any(|note| note.contains("downloading")));
}

#[test]
fn official_metadata_is_trusted_and_community_metadata_is_checked() {
    let scratch = Scratch::new();
    let files = three(scratch.path());
    let dice = &files[3];
    let lying = Packed {
        meta: tampered(&dice.meta, |v| {
            v["entry"]["capabilities"] = serde_json::json!([])
        }),
        name: dice.name.clone(),
        bytes: dice.bytes.clone(),
    };
    // 官方的：照元数据写，能力审批在装的时候照包里真实的清单。
    let mut net = Net::default();
    release(&mut net, "miyu-agent/dice", &[&lying], true);
    let (got, saved) = run(&net, &official(&["miyu-agent/dice"]), &scratch);
    assert_eq!(saved, 0);
    assert!(
        got.index
            .entry("dice")
            .expect("收了")
            .capabilities
            .is_empty()
    );
    // 社区的：照旧下载现读；元数据对得上的照收，对不上的整个仓库不收。
    let community = |net: &mut Net| {
        net.0.insert(
            format!("{API}/search/repositories?q=topic:miyu-package&per_page=100&page=1"),
            br#"{"items": [{"full_name": "someone/dice"}]}"#.to_vec(),
        );
    };
    let topic = Rules {
        sources: vec![Source::Topic("miyu-package".to_string())],
        ..Rules::default()
    };
    let mut net = Net::default();
    community(&mut net);
    release(&mut net, "someone/dice", &[dice], true);
    let (got, saved) = run(&net, &topic, &scratch);
    assert_eq!(saved, 1);
    let entry = got.index.entry("dice").expect("收了");
    assert!(!entry.official);
    assert_eq!(entry.capabilities, ["commands"]);
    let mut net = Net::default();
    community(&mut net);
    release(&mut net, "someone/dice", &[&lying], true);
    let (got, saved) = run(&net, &topic, &scratch);
    assert_eq!(saved, 1);
    assert!(got.index.packages.is_empty(), "{:?}", got.notes);
    assert!(
        got.notes
            .iter()
            .any(|note| note.contains("does not match the package file")),
        "{:?}",
        got.notes
    );
}

/// 读法版本守着：一份固定的包写成的元数据（去掉写它的程序的版本）的哈希。读包写条目的那一套改了、这里红了的，把
/// [`READS`] 加一，再换这里的哈希：旧的元数据文件就不再用，退回下载现读。
#[test]
fn the_reader_version_goes_up_when_what_it_writes_changes() {
    let scratch = Scratch::new();
    let files = three(scratch.path());
    let mut all = Vec::new();
    for one in &files {
        let mut meta: Meta = serde_json::from_slice(&one.meta).expect("读得成");
        meta.miyu = String::new();
        meta.sha256 = String::new();
        meta.size = 0;
        meta.entry.installed = None;
        all.push(meta);
    }
    let text = serde_json::to_string(&all).expect("写得成");
    assert_eq!(
        (READS, hex(&Sha256::digest(text.as_bytes()))),
        (READS, String::from(PINNED)),
        "读法变了：把 meta::READS 加一，再更新这里的哈希\n{text}"
    );
}

/// [`the_reader_version_goes_up_when_what_it_writes_changes`] 守着的哈希。
const PINNED: &str = "a3568726f5acbac24c3d6e183977005830ba788399a48e37df466817341cabf4";

/// 元数据文件名写在作者文档、出厂的「写技能和包」技能里，打包模板照它传：和代码对得上。
#[test]
fn the_docs_name_the_metadata_file_like_the_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = file_name("memes-1.0.miyu");
    assert_eq!(example, "memes-1.0.miyu.json");
    for doc in [
        "docs/zh/dev/packages.md",
        "docs/en/dev/packages.md",
        "resources/packages/base-authoring/skills/package-creator/SKILL.md",
    ] {
        let text = std::fs::read_to_string(root.join(doc)).expect("在");
        assert!(
            text.contains(&format!(".miyu{SUFFIX}")),
            "{doc} 里没写元数据文件名"
        );
    }
}
