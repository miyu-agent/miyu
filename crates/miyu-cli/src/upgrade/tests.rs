//! `miyu upgrade` 走一趟：假的网络（发行版订阅、清单、签名、压缩包都是真造的）、真的钥匙、真的临时目录。每一种停下的地方都不碰
//! 装着的那一份。

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use miyu_source::sign;
use sha2::{Digest, Sha256};

use super::flow::{self, World};
use super::marker::Channel;
use super::net::{Net, NetError};
use super::plan::Version;
use super::swap::tests::{Scratch, new_version, tar_gz};
use super::{Answer, Checked, Said, Step, Upgrade};

const TARGET: &str = "linux-x86_64";

/// 发行版订阅的地址（施工 UP-4：普通网页，不算 GitHub API 的额度）。照写死的字查，不借 `flow` 的。
const FEED: &str = "https://github.com/miyu-agent/miyu/releases.atom";

/// 一个标签的文件从哪下（按标签拼）。
fn download(tag: &str) -> String {
    format!("https://github.com/miyu-agent/miyu/releases/download/{tag}")
}

/// 安装脚本那一路用不到包管理器：问到了就是错（施工 UP-6）。
pub(super) struct NoHost;

impl super::system::Host for NoHost {
    fn query(&self, program: &str, _: &[&str]) -> Result<String, String> {
        panic!("不该问包管理器：{program}")
    }
    fn install(&self, argv: &[String]) -> Result<Option<i32>, String> {
        panic!("不该装包：{argv:?}")
    }
    fn launch(&self, argv: &[String]) -> Result<(), String> {
        panic!("不该起程序：{argv:?}")
    }
    fn has(&self, program: &str) -> bool {
        // AUR 装的只说命令，照有没有 paru、yay 挑；这台假机器上都没有。
        if matches!(program, "/usr/bin/paru" | "/usr/bin/yay") {
            return false;
        }
        panic!("不该找程序：{program}")
    }
    fn root(&self) -> bool {
        panic!("不该问是不是 root")
    }
}

/// 照地址交回准备好的东西，没准备的是 404；记下问过哪些。
struct Fake {
    answers: HashMap<String, Result<Vec<u8>, NetError>>,
    asked: RefCell<Vec<String>>,
}

impl Net for Fake {
    fn get(&self, url: &str, _limit: usize, _quick: bool) -> Result<Vec<u8>, NetError> {
        self.asked.borrow_mut().push(url.to_string());
        self.answers
            .get(url)
            .cloned()
            .unwrap_or(Err(NetError::Status(404)))
    }
}

/// 照 GitHub 的样子写一份订阅：每个标签一个 entry，新的在前。正文是转义过的网页，里面带一个别的标签的链接（不该被认成发行版）。
pub(super) fn feed(tags: &[&str]) -> Vec<u8> {
    let mut text = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<feed xmlns=\"http://www.w3.org/2005/Atom\" xmlns:media=\"http://search.yahoo.com/mrss/\" xml:lang=\"en-US\">\n",
        "  <id>tag:github.com,2008:https://github.com/miyu-agent/miyu/releases</id>\n",
        "  <link type=\"text/html\" rel=\"alternate\" href=\"https://github.com/miyu-agent/miyu/releases\"/>\n",
        "  <link type=\"application/atom+xml\" rel=\"self\" href=\"https://github.com/miyu-agent/miyu/releases.atom\"/>\n",
        "  <title>Release notes from miyu</title>\n",
    ));
    for tag in tags {
        text.push_str(&format!(
            concat!(
                "  <entry>\n",
                "    <id>tag:github.com,2008:Repository/1219967630/{tag}</id>\n",
                "    <link rel=\"alternate\" type=\"text/html\" href=\"https://github.com/miyu-agent/miyu/releases/tag/{tag}\"/>\n",
                "    <title>Miyu {tag}</title>\n",
                "    <content type=\"html\">&lt;p&gt;接着 &lt;a href=&quot;https://github.com/miyu-agent/miyu/releases/tag/v99.0.0&quot;&gt;v99.0.0&lt;/a&gt;&lt;/p&gt;</content>\n",
                "  </entry>\n",
            ),
            tag = tag
        ));
    }
    text.push_str("</feed>\n");
    text.into_bytes()
}

/// 一套：装着 0.9.0 的目录、一把钥匙、发布了 `version`（带全了文件）和 0.8.0（没带文件）的网络。
struct Setup {
    scratch: Scratch,
    /// 安装的顶层（施工 UP-8：`releases/<版本>/`、`current`、`install.toml` 在它下面）。
    dir: PathBuf,
    /// 跑着的 `miyu` 的真实位置：`releases/0.9.0/miyu`。
    exe: PathBuf,
    keys: Vec<sign::PublicKey>,
    net: Fake,
}

impl Setup {
    fn new(name: &str, version: &str) -> Setup {
        let scratch = Scratch::new(&format!("flow-{name}"));
        let exe = scratch.put("install/releases/0.9.0/miyu", "old");
        scratch.put("install/releases/0.9.0/resources/core/a.md", "old resource");
        scratch.put("install/install.toml", "channel = \"script\"\n");
        let dir = scratch.0.join("install");
        super::releases::point(&dir, "0.9.0").unwrap();
        let made = sign::generate().unwrap();
        let keys = vec![sign::PublicKey::from_base64(&made.public).unwrap()];
        let archive = format!("miyu-{version}-{TARGET}.tar.gz");
        let top = new_version(&scratch, &format!("build/miyu-{version}-{TARGET}"));
        let bytes = tar_gz(&top, &format!("miyu-{version}-{TARGET}"));
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let sums = format!(
            "{hash}  {archive}\n{}  miyu-{version}-windows-x86_64.zip\n",
            "0".repeat(64)
        );
        let signature =
            serde_json::to_vec(&sign::sign(sums.as_bytes(), &made.secret).unwrap()).unwrap();
        let base = download(&format!("v{version}"));
        let answers = HashMap::from([
            (
                FEED.to_string(),
                Ok(feed(&[&format!("v{version}"), "v0.8.0"])),
            ),
            (format!("{base}/{archive}"), Ok(bytes)),
            (format!("{base}/SHA256SUMS"), Ok(sums.into_bytes())),
            (format!("{base}/SHA256SUMS.sig"), Ok(signature)),
        ]);
        Setup {
            scratch,
            exe,
            dir,
            keys,
            net: Fake {
                answers,
                asked: RefCell::new(Vec::new()),
            },
        }
    }

    /// 把 `url` 结尾的那一个换成 `answer`。
    fn answer(&mut self, ending: &str, answer: Result<Vec<u8>, NetError>) {
        let url = self
            .net
            .answers
            .keys()
            .find(|url| url.ends_with(ending))
            .cloned()
            .unwrap_or_else(|| panic!("没有 {ending}"));
        self.net.answers.insert(url, answer);
    }

    /// 订阅换成这几个标签。
    fn tags(&mut self, tags: &[&str]) {
        self.net.answers.insert(FEED.to_string(), Ok(feed(tags)));
    }

    fn body(&self, ending: &str) -> Vec<u8> {
        self.net
            .answers
            .iter()
            .find(|(url, _)| url.ends_with(ending))
            .and_then(|(_, answer)| answer.clone().ok())
            .unwrap()
    }

    /// 问过的地址里有没有带 `part` 的。
    fn asked_for(&self, part: &str) -> bool {
        self.net.asked.borrow().iter().any(|url| url.contains(part))
    }
}

/// 照 `setup` 走一趟：现在是 `current`，新版报 `reported`，问的时候答 `answer`。交回说的、走过的步、问过几次。
fn run(
    setup: &Setup,
    args: Upgrade,
    current: &str,
    reported: &str,
    answer: Answer,
) -> (Said, Vec<Step>, usize) {
    let mut steps = Vec::new();
    let mut asked = 0;
    let reported = reported.to_string();
    let version_of = move |_: &Path| Ok(reported.clone());
    let mut ask = |_: &Version, _: &Version| {
        asked += 1;
        answer
    };
    let mut step = |step: Step| steps.push(step);
    let mut rename = |from: &Path, to: &Path| fs::rename(from, to);
    let mut point = |top: &Path, version: &str| crate::upgrade::releases::point(top, version);
    let mut world = World {
        exe: setup.exe.clone(),
        net: &setup.net,
        keys: setup.keys.clone(),
        target: Some(TARGET),
        exe_suffix: "",
        current: Version::parse(current).unwrap(),
        version_of: &version_of,
        ask: &mut ask,
        step: &mut step,
        rename: &mut rename,
        point: &mut point,
        host: &NoHost,
        temp: setup.scratch.0.clone(),
        language: crate::language::Language::English,
    };
    let said = flow::run(&args, &mut world);
    drop(world);
    (said, steps, asked)
}

fn plain() -> Upgrade {
    Upgrade {
        prerelease: false,
        yes: false,
        check: false,
        format: crate::Format::Text,
        reopen: false,
        rollback: false,
    }
}

/// 装着的那一份没动：`current` 还指着 0.9.0，没有多出新版的目录，暂存删了。
fn untouched(setup: &Setup) {
    assert_eq!(fs::read_to_string(&setup.exe).unwrap(), "old");
    assert_eq!(
        super::releases::current(&setup.dir).as_deref(),
        Some("0.9.0")
    );
    assert!(!setup.dir.join("releases/1.0.0").exists(), "没换成的不留");
    assert!(
        !setup.dir.join("releases/.miyu-upgrade").exists(),
        "暂存删了"
    );
}

/// 施工 UP-8：新版整份解进 `releases/1.0.0/`，`current` 换过去；留新版和换之前的 0.9.0，更旧的 0.8.0 删掉；上一次留下的暂存先删；
/// 标记、顶层别的东西不动。
#[test]
fn a_script_install_upgrades_into_a_new_release_folder() {
    let setup = Setup::new("ok", "1.0.0");
    setup.scratch.put("install/releases/0.8.0/miyu", "oldest");
    setup
        .scratch
        .put("install/releases/.miyu-upgrade/x", "left over");
    setup.scratch.put("install/notes.txt", "mine");
    let (said, steps, asked) = run(&setup, plain(), "0.9.0", "miyu 1.0.0\n", Answer::Yes);
    assert_eq!(
        said,
        Said::Upgraded {
            from: "0.9.0".to_string(),
            to: "1.0.0".to_string(),
            left: None,
        }
    );
    assert_eq!(asked, 1);
    assert_eq!(
        steps,
        vec![
            Step::Downloading(format!("miyu-1.0.0-{TARGET}.tar.gz")),
            Step::Checking,
            Step::Replacing
        ]
    );
    assert_eq!(
        super::releases::current(&setup.dir).as_deref(),
        Some("1.0.0")
    );
    let current = setup.dir.join("current");
    assert_eq!(fs::read_to_string(current.join("miyu")).unwrap(), "new");
    assert_eq!(fs::read_to_string(current.join("miyu-tui")).unwrap(), "new");
    assert_eq!(
        fs::read_to_string(current.join("resources/core/a.md")).unwrap(),
        "new resource"
    );
    assert_eq!(fs::read_to_string(&setup.exe).unwrap(), "old", "上一版留着");
    assert!(!setup.dir.join("releases/0.8.0").exists(), "更旧的删了");
    assert!(!setup.dir.join("releases/.miyu-upgrade").exists());
    assert_eq!(
        fs::read_to_string(setup.dir.join("install.toml")).unwrap(),
        "channel = \"script\"\n",
        "标记留着"
    );
    assert_eq!(
        fs::read_to_string(setup.dir.join("notes.txt")).unwrap(),
        "mine"
    );
    assert!(setup.scratch.0.join("build").is_dir(), "只动安装目录");

    // 回退（`--rollback`）：current 指回 0.9.0；再回退就没有更早的了。
    let rollback = Upgrade {
        rollback: true,
        ..plain()
    };
    let (said, _, _) = run(&setup, rollback.clone(), "1.0.0", "", Answer::No);
    assert_eq!(
        said,
        Said::RolledBack {
            from: "1.0.0".to_string(),
            to: "0.9.0".to_string()
        }
    );
    assert_eq!(said.code(), 0);
    assert_eq!(fs::read_to_string(current.join("miyu")).unwrap(), "old");
    let (said, _, _) = run(&setup, rollback, "0.9.0", "", Answer::No);
    assert_eq!(said, Said::NoPrevious("0.9.0".to_string()));
    assert!(setup.net.asked.borrow().len() <= 4, "回退不上网");
}

#[test]
fn package_managers_and_unmarked_installs_are_only_told_what_to_do() {
    for (marker, said) in [
        (
            Some("channel = \"aur\"\n"),
            Said::PackageManager(Channel::Aur, "paru -Syu"),
        ),
        (
            Some("channel = \"brew\"\n"),
            Said::PackageManager(Channel::Brew, "brew upgrade"),
        ),
        (None, Said::Unmarked(super::download_page())),
    ] {
        let setup = Setup::new("manager", "1.0.0");
        match marker {
            Some(text) => drop(setup.scratch.put("install/install.toml", text)),
            None => fs::remove_file(setup.dir.join("install.toml")).unwrap(),
        }
        let (got, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
        assert_eq!(got, said);
        assert_eq!(got.code(), 0);
        assert!(setup.net.asked.borrow().is_empty(), "不上网");
        untouched(&setup);
    }
}

#[test]
fn a_bad_marker_or_no_keys_or_an_unknown_system_stops_before_the_network() {
    let setup = Setup::new("marker", "1.0.0");
    setup
        .scratch
        .put("install/install.toml", "channel = \"apt\"\n");
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
    assert!(
        matches!(said, Said::BadMarker(_, ref why) if why.contains("apt")),
        "{said:?}"
    );

    let mut setup = Setup::new("nokeys", "1.0.0");
    setup.keys.clear();
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
    assert_eq!(said, Said::NoKeys);
    assert!(setup.net.asked.borrow().is_empty());
    untouched(&setup);
}

/// 订阅没拿到：连不上、别的状态码（github.com 自己偶尔也回 429）照原样说；回的不是 Atom 订阅（网页、空的）说读不了列表。
#[test]
fn network_trouble_is_named() {
    for (answer, said) in [
        (
            Err(NetError::Offline("dns".to_string())),
            Said::Net(NetError::Offline("dns".to_string())),
        ),
        (Err(NetError::Status(429)), Said::Net(NetError::Status(429))),
        (Err(NetError::Status(500)), Said::Net(NetError::Status(500))),
        (Ok(b"<html>".to_vec()), Said::BadFeed(FEED.to_string())),
        (Ok(Vec::new()), Said::BadFeed(FEED.to_string())),
        (Ok(vec![0xff, 0xfe]), Said::BadFeed(FEED.to_string())),
    ] {
        let mut setup = Setup::new("net", "1.0.0");
        setup.answer("releases.atom", answer);
        let (got, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
        assert_eq!(got, said);
        assert_eq!(got.code(), 1);
        assert!(!setup.asked_for("api.github.com"), "不走 API");
        untouched(&setup);
    }
}

#[test]
fn nothing_newer_means_up_to_date_and_prereleases_need_pre() {
    let setup = Setup::new("same", "1.0.0");
    let (said, _, asked) = run(&setup, plain(), "1.0.0", "miyu 1.0.0", Answer::Yes);
    assert_eq!(said, Said::UpToDate("1.0.0".to_string()));
    assert_eq!(asked, 0);
    let (said, _, _) = run(&setup, plain(), "1.1.0", "miyu 1.0.0", Answer::Yes);
    assert_eq!(said, Said::UpToDate("1.1.0".to_string()), "不降级");

    let setup = Setup::new("pre", "1.0.0-rc.1");
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0-rc.1", Answer::Yes);
    assert_eq!(
        said,
        Said::UpToDate("0.9.0".to_string()),
        "预发布不算，剩下的 0.8.0 不比现在新"
    );
    let (said, _, _) = run(
        &setup,
        Upgrade {
            prerelease: true,
            yes: true,
            check: false,
            format: crate::Format::Text,
            reopen: false,
            rollback: false,
        },
        "0.9.0",
        "miyu 1.0.0-rc.1",
        Answer::No,
    );
    assert!(
        matches!(said, Said::Upgraded { ref to, .. } if to == "1.0.0-rc.1"),
        "{said:?}"
    );
}

#[test]
fn the_answer_decides_and_yes_skips_the_question() {
    let setup = Setup::new("answer", "1.0.0");
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::No);
    assert_eq!(said, Said::Cancelled);
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Closed);
    assert_eq!(said, Said::Unconfirmed);
    untouched(&setup);
    let (said, _, asked) = run(
        &setup,
        Upgrade {
            prerelease: false,
            yes: true,
            check: false,
            format: crate::Format::Text,
            reopen: false,
            rollback: false,
        },
        "0.9.0",
        "miyu 1.0.0",
        Answer::No,
    );
    assert!(matches!(said, Said::Upgraded { .. }), "{said:?}");
    assert_eq!(asked, 0);
}

mod check;
mod desktop;
mod feed;
mod refused;
mod system;
mod words;
