//! 发行版里的 deb、rpm、pacman 包（施工 UP-6）：假的包管理器、假的网络、真的钥匙。查装了哪几个、下载同名的新版、对 SHA-256、
//! 照包管理器拼命令；root 直接装、有 `pkexec` 经它、都没有的说 `sudo` 的整条；取消、没授权、装失败分开说。

use std::cell::RefCell;

use super::*;
use crate::upgrade::system::{Host, file_name};

/// 假的包管理器：查询照 `listed` 回，装包交回 `code`，记下问过、装过的。
struct Packages {
    listed: String,
    root: bool,
    present: Vec<&'static str>,
    code: Option<i32>,
    queried: RefCell<Vec<String>>,
    ran: RefCell<Vec<Vec<String>>>,
}

impl Packages {
    fn new(listed: &str) -> Packages {
        Packages {
            listed: listed.to_string(),
            root: true,
            present: Vec::new(),
            code: Some(0),
            queried: RefCell::new(Vec::new()),
            ran: RefCell::new(Vec::new()),
        }
    }
}

impl Host for Packages {
    fn query(&self, program: &str, args: &[&str]) -> Result<String, String> {
        self.queried
            .borrow_mut()
            .push(format!("{program} {}", args.join(" ")));
        Ok(self.listed.clone())
    }
    fn install(&self, argv: &[String]) -> Result<Option<i32>, String> {
        // 装的那一刻包都在、内容是下载的那一份。
        for file in argv
            .iter()
            .filter(|word| word.starts_with('/') && word.contains("miyu-upgrade-"))
        {
            assert!(fs::read(file).unwrap().starts_with(b"package "), "{file}");
        }
        self.ran.borrow_mut().push(argv.to_vec());
        Ok(self.code)
    }
    fn launch(&self, argv: &[String]) -> Result<(), String> {
        panic!("系统包不起不等的程序：{argv:?}")
    }
    fn has(&self, program: &str) -> bool {
        self.present.contains(&program)
    }
    fn root(&self) -> bool {
        self.root
    }
}

/// 发布了 1.0.0：`files` 里每个包的内容是 `package <名字>`，清单、签名都对。装着的是 0.9.0，标记写 `channel`。
fn published(name: &str, channel: &str, files: &[String]) -> (Setup, PathBuf) {
    let mut setup = Setup::new(name, "1.0.0");
    setup.scratch.put(
        "install/install.toml",
        &format!("channel = \"{channel}\"\n"),
    );
    let made = sign::generate().unwrap();
    setup.keys = vec![sign::PublicKey::from_base64(&made.public).unwrap()];
    let base = download("v1.0.0");
    let mut sums = String::new();
    for file in files {
        let bytes = format!("package {file}").into_bytes();
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        sums.push_str(&format!("{hash}  {file}\n"));
        setup
            .net
            .answers
            .insert(format!("{base}/{file}"), Ok(bytes));
    }
    let signature =
        serde_json::to_vec(&sign::sign(sums.as_bytes(), &made.secret).unwrap()).unwrap();
    setup
        .net
        .answers
        .insert(format!("{base}/SHA256SUMS"), Ok(sums.into_bytes()));
    setup
        .net
        .answers
        .insert(format!("{base}/SHA256SUMS.sig"), Ok(signature));
    let temp = setup.scratch.0.join("tmp");
    fs::create_dir_all(&temp).unwrap();
    (setup, temp)
}

/// 这几个包 1.0.0 的文件名。
fn names(packages: &[&str], channel: Channel) -> Vec<String> {
    packages
        .iter()
        .map(|package| file_name(package, "1.0.0", "x86_64", channel))
        .collect()
}

/// 照 `setup` 走一趟，系统包那一路用 `host`，问的时候答 `answer`。
fn upgrade(setup: &Setup, host: &Packages, temp: &Path, args: Upgrade, answer: Answer) -> Said {
    let version_of =
        |_: &Path| -> Result<String, String> { panic!("系统包不跑新版的 --version") };
    let mut ask = |_: &Version, _: &Version| answer;
    let mut step = |_: Step| {};
    let mut rename =
        |_: &Path, _: &Path| -> io::Result<()> { panic!("系统包不自己换文件") };
    let mut point = |top: &Path, version: &str| crate::upgrade::releases::point(top, version);
    let mut world = World {
        exe: setup.dir.join("miyu"),
        net: &setup.net,
        keys: setup.keys.clone(),
        target: Some(TARGET),
        exe_suffix: "",
        current: Version::parse("0.9.0").unwrap(),
        version_of: &version_of,
        ask: &mut ask,
        step: &mut step,
        rename: &mut rename,
        point: &mut point,
        host,
        temp: temp.to_path_buf(),
    };
    flow::run(&args, &mut world)
}

/// 下载的包放的目录（施工 UP-6：别人也能读的临时目录）。
fn staged(temp: &Path) -> Vec<PathBuf> {
    fs::read_dir(temp)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[test]
fn installed_deb_packages_are_upgraded_together_by_apt() {
    let files = names(&["miyu-core", "miyu-tui", "miyu-agent"], Channel::Deb);
    assert_eq!(
        files[2], "miyu-agent-1.0.0-linux-any.deb",
        "终端版的虚包不分架构"
    );
    let (setup, temp) = published("sys-deb", "deb", &files);
    let host = Packages::new(
        "miyu-core\tinstalled\nmiyu-tui\tinstalled\nmiyu-agent\tinstalled\nmiyu-webui\tconfig-files\n",
    );
    let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
    assert_eq!(
        said,
        Said::Installed {
            from: "0.9.0".to_string(),
            to: "1.0.0".to_string(),
            packages: vec![
                "miyu-core".to_string(),
                "miyu-tui".to_string(),
                "miyu-agent".to_string()
            ],
        },
        "只剩配置文件的不算装着"
    );
    assert_eq!(said.code(), 0);
    let queried = host.queried.borrow();
    assert!(
        queried[0].starts_with(
            "/usr/bin/dpkg-query -W -f=${Package}\t${db:Status-Status}\n miyu-core miyu-tui"
        ),
        "{queried:?}"
    );
    let ran = host.ran.borrow();
    assert_eq!(ran.len(), 1);
    assert_eq!(
        ran[0][..3],
        ["/usr/bin/apt-get", "install", "-y"],
        "root 直接装"
    );
    let installed: Vec<&str> = ran[0][3..]
        .iter()
        .map(|file| file.rsplit(['/', '\\']).next().unwrap())
        .collect();
    assert_eq!(
        installed,
        files.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(ran[0][3..].iter().all(|file| Path::new(file).is_absolute()));
    assert!(staged(&temp).is_empty(), "装完删掉下载的包");
    untouched(&setup);
}

#[test]
fn without_root_it_goes_through_pkexec_and_its_answers_are_told_apart() {
    let files = names(&["miyu-agent-desktop"], Channel::Deb);
    for (code, want) in [
        (Some(0), None),
        (Some(126), Some(Said::AuthCancelled)),
        (Some(127), Some(Said::AuthFailed)),
        (
            Some(100),
            Some(Said::Failed(
                "install".to_string(),
                "exit status 100".to_string(),
            )),
        ),
    ] {
        let (setup, temp) = published("sys-pkexec", "deb", &files);
        let mut host = Packages::new("miyu-agent-desktop\tinstalled\n");
        host.root = false;
        host.present = vec!["/usr/bin/pkexec"];
        host.code = code;
        let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
        match want {
            None => assert!(matches!(said, Said::Installed { .. }), "{said:?}"),
            Some(want) => {
                assert_eq!(said, want);
                assert_eq!(said.code(), 1);
            }
        }
        assert_eq!(
            host.ran.borrow()[0][..2],
            ["/usr/bin/pkexec", "/usr/bin/apt-get"]
        );
        assert!(staged(&temp).is_empty());
    }
}

#[test]
fn without_pkexec_the_sudo_command_is_given_and_the_packages_kept() {
    let files = names(&["miyu-core"], Channel::Deb);
    let (setup, temp) = published("sys-sudo", "deb", &files);
    let mut host = Packages::new("miyu-core\tinstalled\n");
    host.root = false;
    let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
    let Said::NeedsRoot(command) = &said else {
        panic!("{said:?}")
    };
    // 包的路径是绝对路径（Windows 上跑测试时是 `C:\…`，照样认）。
    let file = command
        .strip_prefix("sudo /usr/bin/apt-get install -y ")
        .unwrap_or_else(|| panic!("{command}"));
    assert!(
        Path::new(file).is_absolute() && file.ends_with(&files[0]),
        "{command}"
    );
    assert!(host.ran.borrow().is_empty(), "不自己 sudo");
    assert_eq!(said.code(), 1);
    let kept = staged(&temp);
    assert_eq!(kept.len(), 1, "下载的包留着，人照着敲");
    assert!(kept[0].join(&files[0]).is_file());
}

#[test]
fn rpm_goes_to_dnf_then_zypper_then_rpm_and_pacman_to_pacman() {
    let rpm = names(&["miyu-core", "miyu-webui"], Channel::Rpm);
    for (present, head) in [
        (
            vec!["/usr/bin/dnf", "/usr/bin/zypper"],
            vec!["/usr/bin/dnf", "install", "-y"],
        ),
        (
            vec!["/usr/bin/zypper"],
            vec![
                "/usr/bin/zypper",
                "--non-interactive",
                "install",
                "--allow-unsigned-rpm",
            ],
        ),
        (vec![], vec!["/usr/bin/rpm", "-U"]),
    ] {
        let (setup, temp) = published("sys-rpm", "rpm", &rpm);
        let mut host = Packages::new("miyu-core\npackage miyu-tui is not installed\nmiyu-webui\n");
        host.present = present;
        let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
        assert!(
            matches!(said, Said::Installed { ref packages, .. } if packages.len() == 2),
            "{said:?}"
        );
        assert_eq!(host.ran.borrow()[0][..head.len()], head[..]);
        assert!(host.queried.borrow()[0].starts_with("/usr/bin/rpm -q --qf %{NAME}\n"));
    }
    let pacman = names(&["miyu-agent-desktop"], Channel::Pacman);
    assert_eq!(
        pacman[0],
        "miyu-agent-desktop-1.0.0-linux-x86_64.pkg.tar.zst"
    );
    let (setup, temp) = published("sys-pacman", "pacman", &pacman);
    // `pacman -Q` 也认「提供」的名字：桌面版提供 miyu-core、miyu-webui、miyu-applet，问这几个都报出桌面版那一行（核心 RL-9 的 CI
    // 实测）。照每行的包名本身认，只算桌面版一个，不当成装了核心。
    let provided = "miyu-agent-desktop 2026.11.0rc6-1\n".repeat(4);
    let host = Packages::new(&provided);
    let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
    assert!(
        matches!(&said, Said::Installed { packages, .. } if packages == &["miyu-agent-desktop"]),
        "{said:?}"
    );
    assert_eq!(host.ran.borrow()[0].len(), 4, "只装桌面版一个包");
    assert_eq!(
        host.ran.borrow()[0][..3],
        ["/usr/bin/pacman", "-U", "--noconfirm"]
    );
    assert!(host.queried.borrow()[0].starts_with("/usr/bin/pacman -Q miyu-core"));
}

/// AUR 装的（标记 `aur`）照 pacman 那一路：下载发行页里同名的 `.pkg.tar.zst`，经 `pkexec` 交给 `pacman -U`，不要 paru、yay。
#[test]
fn aur_installs_upgrade_with_the_release_pacman_packages() {
    let packages = names(&["miyu-core", "miyu-tui", "miyu-agent"], Channel::Pacman);
    assert!(
        packages[2].ends_with("-linux-any.pkg.tar.zst"),
        "{packages:?}"
    );
    let (setup, temp) = published("sys-aur", "aur", &packages);
    let host = Packages::new(
        "miyu-core 2026.11.0rc6-1\nmiyu-tui 2026.11.0rc6-1\nmiyu-agent 2026.11.0rc6-1\n",
    );
    let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
    assert!(
        matches!(&said, Said::Installed { packages, .. } if packages.len() == 3),
        "{said:?}"
    );
    let ran = host.ran.borrow();
    assert_eq!(ran[0][..3], ["/usr/bin/pacman", "-U", "--noconfirm"]);
    assert_eq!(ran[0].len(), 6, "三个包一起装");
    assert!(host.queried.borrow()[0].starts_with("/usr/bin/pacman -Q"));
}

#[test]
fn nothing_is_installed_when_something_is_off() {
    let files = names(&["miyu-core"], Channel::Deb);
    // 一个都没装：不上网。
    let (setup, temp) = published("sys-none", "deb", &files);
    let host = Packages::new("");
    assert_eq!(
        upgrade(&setup, &host, &temp, plain(), Answer::Yes),
        Said::NoPackages
    );
    assert!(setup.net.asked.borrow().is_empty());
    // 发布里没有装着的那一个：问之前停。
    let (setup, temp) = published("sys-lacks", "deb", &files);
    let host = Packages::new("miyu-core\tinstalled\nmiyu-tui\tinstalled\n");
    let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
    assert_eq!(
        said,
        Said::MissingAsset("SHA256SUMS: miyu-tui-1.0.0-linux-x86_64.deb".to_string())
    );
    // 被改过的包：不装，下载的删掉。
    let (mut setup, temp) = published("sys-tampered", "deb", &files);
    setup.answer(&files[0], Ok(b"package evil".to_vec()));
    let host = Packages::new("miyu-core\tinstalled\n");
    assert_eq!(
        upgrade(&setup, &host, &temp, plain(), Answer::Yes),
        Said::HashMismatch(files[0].clone())
    );
    assert!(host.ran.borrow().is_empty());
    assert!(staged(&temp).is_empty());
    // 答不升：包都不下。
    let (setup, temp) = published("sys-no", "deb", &files);
    let host = Packages::new("miyu-core\tinstalled\n");
    assert_eq!(
        upgrade(&setup, &host, &temp, plain(), Answer::No),
        Said::Cancelled
    );
    assert!(!setup.asked_for(&files[0]));
    // 已是最新：不装。
    let (mut setup, temp) = published("sys-same", "deb", &files);
    setup.tags(&["v0.9.0"]);
    let host = Packages::new("miyu-core\tinstalled\n");
    assert_eq!(
        upgrade(&setup, &host, &temp, plain(), Answer::Yes),
        Said::UpToDate("0.9.0".to_string())
    );
    assert!(host.ran.borrow().is_empty());
}
#[test]
fn independent_component_versions_and_desktop_meta_migration_are_resolved() {
    // 施工 IR-4：组件包版本号与核心不同时，按 SHA256SUMS 里的实际文件名解析；
    // 旧版桌面一体包升级到元包时自动补齐核心、网页、托盘三个依赖包。
    let files = vec![
        "miyu-core-1.0.0-linux-x86_64.deb".to_string(),
        "miyu-tui-1.0.5-linux-x86_64.deb".to_string(),
        "miyu-webui-1.0.3-linux-x86_64.deb".to_string(),
        "miyu-applet-1.0.0-linux-x86_64.deb".to_string(),
        "miyu-agent-1.0.0-linux-any.deb".to_string(),
        "miyu-agent-desktop-1.0.0-linux-any.deb".to_string(),
    ];
    let (setup, temp) = published("sys-ir4", "deb", &files);
    let host = Packages::new("miyu-agent-desktop\tinstalled\nmiyu-tui\tinstalled\n");
    let said = upgrade(&setup, &host, &temp, plain(), Answer::Yes);
    assert_eq!(
        said,
        Said::Installed {
            from: "0.9.0".to_string(),
            to: "1.0.0".to_string(),
            packages: vec![
                "miyu-core".to_string(),
                "miyu-tui".to_string(),
                "miyu-webui".to_string(),
                "miyu-applet".to_string(),
                "miyu-agent-desktop".to_string(),
            ],
        }
    );
    let ran = host.ran.borrow();
    let installed: Vec<&str> = ran[0][3..]
        .iter()
        .map(|file| file.rsplit(['/', '\\']).next().unwrap())
        .collect();
    assert_eq!(
        installed,
        vec![
            "miyu-core-1.0.0-linux-x86_64.deb",
            "miyu-tui-1.0.5-linux-x86_64.deb",
            "miyu-webui-1.0.3-linux-x86_64.deb",
            "miyu-applet-1.0.0-linux-x86_64.deb",
            "miyu-agent-desktop-1.0.0-linux-any.deb",
        ]
    );
}

#[test]
fn resolve_asset_distinguishes_miyu_agent_and_miyu_agent_desktop_with_independent_versions() {
    // 审查意见四.5：SHA256SUMS 同时包含 miyu-agent 与 miyu-agent-desktop，且版本号均与核心不同时，
    // miyu-agent- 前缀不得误匹配 miyu-agent-desktop-<ver>（ver 须以数字开头）。
    let sums = concat!(
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  miyu-core-1.0.0-linux-x86_64.deb\n",
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  miyu-agent-1.0.2-linux-any.deb\n",
        "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  miyu-agent-desktop-1.0.4-linux-any.deb\n",
    );
    assert_eq!(
        crate::upgrade::system::resolve_asset(sums, "miyu-agent", "1.0.0", "x86_64", Channel::Deb)
            .as_deref(),
        Some("miyu-agent-1.0.2-linux-any.deb")
    );
    assert_eq!(
        crate::upgrade::system::resolve_asset(
            sums,
            "miyu-agent-desktop",
            "1.0.0",
            "x86_64",
            Channel::Deb,
        )
        .as_deref(),
        Some("miyu-agent-desktop-1.0.4-linux-any.deb")
    );
    // 阶段一/二一体包（linux-x86_64）同样可解析。
    let monolithic_sums = concat!(
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  miyu-agent-1.0.2-linux-any.pkg.tar.zst\n",
        "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd  miyu-agent-desktop-1.0.4-linux-x86_64.pkg.tar.zst\n",
    );
    assert_eq!(
        crate::upgrade::system::resolve_asset(
            monolithic_sums,
            "miyu-agent-desktop",
            "1.0.0",
            "x86_64",
            Channel::Pacman,
        )
        .as_deref(),
        Some("miyu-agent-desktop-1.0.4-linux-x86_64.pkg.tar.zst")
    );
}
