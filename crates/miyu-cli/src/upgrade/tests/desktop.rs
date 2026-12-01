//! 桌面版的软件内升级（施工 UP-7）：假的 `msiexec`、`hdiutil`、`ditto`、`plutil`，假的网络、真的钥匙、真的临时目录。Windows 照
//! 界面语言挑 MSI、交给 `msiexec` 不等；macOS 挂 dmg、核对、拷进同一块盘的暂存、两次改名换掉 `.app`，出错照原样留着旧的。真升一次
//! 要在真机上（Mac 真机、Windows 虚拟机）。

use std::cell::RefCell;

use super::*;
use crate::language::Language;
use crate::upgrade::desktop::{macos, windows};
use crate::upgrade::system::Host;

/// 假的系统：`plutil` 回 `shown`；`hdiutil attach` 照挂载点摆一个 `Miyu.app`，`ditto` 照样拷；`codes` 里写了的命令照它回退出码。
struct Desktop {
    shown: String,
    codes: Vec<(&'static str, i32)>,
    ran: RefCell<Vec<Vec<String>>>,
    launched: RefCell<Vec<Vec<String>>>,
}

impl Desktop {
    fn new(shown: &str) -> Desktop {
        Desktop {
            shown: shown.to_string(),
            codes: Vec::new(),
            ran: RefCell::new(Vec::new()),
            launched: RefCell::new(Vec::new()),
        }
    }

    /// 跑过的命令里第二个词（`attach`、`detach`）或者程序名。
    fn ran(&self) -> Vec<String> {
        self.ran
            .borrow()
            .iter()
            .map(|argv| match argv[0].as_str() {
                "/usr/bin/hdiutil" => argv[1].clone(),
                other => other.rsplit('/').next().unwrap().to_string(),
            })
            .collect()
    }
}

impl Host for Desktop {
    fn query(&self, program: &str, args: &[&str]) -> Result<String, String> {
        assert_eq!(program, "/usr/bin/plutil");
        // 路径照 `Path::join` 拼，Windows 上跑测试时分隔符是 `\`。
        let plist = args.last().unwrap().replace('\\', "/");
        assert!(plist.ends_with("Miyu.app/Contents/Info.plist"), "{plist}");
        Ok(format!("{}\n", self.shown))
    }
    fn install(&self, argv: &[String]) -> Result<Option<i32>, String> {
        self.ran.borrow_mut().push(argv.to_vec());
        let word = if argv[0].ends_with("hdiutil") {
            argv[1].as_str()
        } else {
            "ditto"
        };
        if let Some((_, code)) = self.codes.iter().find(|(name, _)| *name == word) {
            return Ok(Some(*code));
        }
        match word {
            "attach" => {
                let mount = Path::new(&argv[argv.len() - 2]);
                fs::create_dir_all(mount.join("Miyu.app/Contents/MacOS")).unwrap();
                fs::write(mount.join("Miyu.app/Contents/MacOS/miyu"), "new").unwrap();
            }
            "ditto" => {
                let to = Path::new(&argv[2]);
                fs::create_dir_all(to.join("Contents/MacOS")).unwrap();
                fs::write(to.join("Contents/MacOS/miyu"), "new").unwrap();
            }
            _ => {}
        }
        Ok(Some(0))
    }
    fn launch(&self, argv: &[String]) -> Result<(), String> {
        self.launched.borrow_mut().push(argv.to_vec());
        Ok(())
    }
    fn has(&self, _: &str) -> bool {
        false
    }
    fn root(&self) -> bool {
        false
    }
}

/// 发布了 1.0.0 的 `files`（内容是 `desktop <名字>`）。`exe` 是装着的程序相对临时目录的位置，标记 `marker` 写在它旁边（没有的不写）。
fn published(name: &str, exe: &str, marker: Option<&str>, files: &[String]) -> (Setup, PathBuf) {
    let mut setup = Setup::new(name, "1.0.0");
    fs::remove_file(setup.dir.join("install.toml")).unwrap();
    let exe = setup.scratch.put(exe, "old");
    if let Some(marker) = marker {
        fs::write(exe.with_file_name("install.toml"), marker).unwrap();
    }
    let made = sign::generate().unwrap();
    setup.keys = vec![sign::PublicKey::from_base64(&made.public).unwrap()];
    let base = download("v1.0.0");
    let mut sums = String::new();
    for file in files {
        let bytes = format!("desktop {file}").into_bytes();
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
    (setup, exe)
}

/// 走一趟：程序在 `exe`，新版报 `reported`，界面语言 `language`。
fn upgrade(setup: &Setup, exe: &Path, host: &Desktop, reported: &str, language: Language) -> Said {
    let reported = reported.to_string();
    let version_of = move |_: &Path| Ok(reported.clone());
    let mut ask = |_: &Version, _: &Version| Answer::Yes;
    let mut step = |_: Step| {};
    let mut rename = |from: &Path, to: &Path| fs::rename(from, to);
    let temp = setup.scratch.0.join("tmp");
    fs::create_dir_all(&temp).unwrap();
    let mut point = |top: &Path, version: &str| crate::upgrade::releases::point(top, version);
    let mut world = World {
        exe: exe.to_path_buf(),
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
        temp,
        language,
    };
    flow::run(&plain(), &mut world)
}

#[test]
fn an_msi_install_hands_the_new_msi_to_msiexec_and_leaves() {
    let files = [
        windows::msi_name("1.0.0", Language::Chinese),
        windows::msi_name("1.0.0", Language::English),
    ];
    assert_eq!(
        files[0],
        "miyu-agent-desktop-1.0.0-windows-x86_64-zh-CN.msi"
    );
    let (setup, exe) = published(
        "desk-msi",
        "Miyu/miyu.exe",
        Some("channel = \"msi\"\n"),
        &files,
    );
    let host = Desktop::new("");
    let said = upgrade(&setup, &exe, &host, "", Language::English);
    assert_eq!(said, Said::MsiStarted("1.0.0".to_string()));
    assert_eq!(said.code(), 0);
    let launched = host.launched.borrow();
    assert_eq!(launched.len(), 1, "不等它");
    let argv = &launched[0];
    assert!(argv[0].ends_with(r"\System32\msiexec.exe"), "{argv:?}");
    assert_eq!(argv[1], "/i");
    assert!(argv[2].ends_with(&files[1]), "照界面语言挑：{argv:?}");
    assert_eq!(
        argv[3..],
        ["/passive", "/promptrestart", "AUTOLAUNCHAPP=True"]
    );
    assert_eq!(
        fs::read(&argv[2]).unwrap(),
        format!("desktop {}", files[1]).into_bytes()
    );
    assert_eq!(fs::read_to_string(&exe).unwrap(), "old", "程序由安装程序换");
}

#[test]
fn msiexec_is_found_under_the_system_root() {
    let msi = Path::new(r"C:\Temp\a.msi");
    assert_eq!(
        windows::msiexec(Some(r"D:\Win\"), msi)[0],
        r"D:\Win\System32\msiexec.exe"
    );
    assert_eq!(
        windows::msiexec(None, msi)[0],
        r"C:\Windows\System32\msiexec.exe"
    );
    assert_eq!(
        windows::msiexec(Some(""), msi)[0],
        r"C:\Windows\System32\msiexec.exe"
    );
}

#[test]
fn a_dmg_install_swaps_the_app_through_a_stage_on_the_same_disk() {
    let files = [macos::dmg_name("1.0.0")];
    let (setup, exe) = published(
        "desk-dmg",
        "Applications/Miyu.app/Contents/MacOS/miyu",
        None,
        &files,
    );
    let app = setup.scratch.0.join("Applications/Miyu.app");
    let host = Desktop::new("1.0.0");
    let said = upgrade(&setup, &exe, &host, "miyu 1.0.0\n", Language::Chinese);
    assert_eq!(
        said,
        Said::AppReplaced {
            from: "0.9.0".to_string(),
            to: "1.0.0".to_string(),
            app,
        }
    );
    assert_eq!(said.code(), 0);
    assert_eq!(host.ran(), ["attach", "ditto", "detach"]);
    assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
    assert!(
        !setup.scratch.0.join("Applications/.Miyu-upgrade").exists(),
        "暂存删了"
    );
    let lines = Language::Chinese.upgrade(&said).join("\n");
    assert!(
        lines.contains("miyu web stop"),
        "不停核心和网页，说怎么重启：{lines}"
    );
}

#[test]
fn a_dmg_that_does_not_check_out_leaves_the_app_alone() {
    let files = [macos::dmg_name("1.0.0")];
    for (shown, reported, code, want) in [
        ("0.9.5", "miyu 1.0.0", None, "1.0.0"),
        ("1.0.0", "miyu 0.9.5", None, "miyu 1.0.0"),
        ("1.0.0", "miyu 1.0.0", Some(("attach", 1)), "attach"),
        ("1.0.0", "miyu 1.0.0", Some(("ditto", 1)), "copy"),
    ] {
        let (setup, exe) = published(
            "desk-dmg-bad",
            "Applications/Miyu.app/Contents/MacOS/miyu",
            None,
            &files,
        );
        let mut host = Desktop::new(shown);
        host.codes.extend(code);
        let said = upgrade(&setup, &exe, &host, reported, Language::Chinese);
        match &said {
            Said::WrongVersion { expected, .. } => assert_eq!(expected, want),
            Said::Failed(step, _) => assert_eq!(step, want),
            other => panic!("{other:?}"),
        }
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old", "{said:?}");
        assert!(!setup.scratch.0.join("Applications/.Miyu-upgrade").exists());
        if code.is_none_or(|(name, _)| name != "attach") {
            assert_eq!(
                host.ran().last().map(String::as_str),
                Some("detach"),
                "挂上的卸下"
            );
        }
    }
}

#[test]
fn a_cask_install_is_told_its_brew_command() {
    let (setup, exe) = published(
        "desk-cask",
        "Applications/Miyu.app/Contents/MacOS/miyu",
        None,
        &[],
    );
    struct Cask;
    impl Host for Cask {
        fn query(&self, _: &str, _: &[&str]) -> Result<String, String> {
            unreachable!()
        }
        fn install(&self, _: &[String]) -> Result<Option<i32>, String> {
            unreachable!()
        }
        fn launch(&self, _: &[String]) -> Result<(), String> {
            unreachable!()
        }
        fn has(&self, path: &str) -> bool {
            path.ends_with("Caskroom/miyu-agent-desktop")
        }
        fn root(&self) -> bool {
            false
        }
    }
    let version_of = |_: &Path| -> Result<String, String> { unreachable!() };
    let mut ask = |_: &Version, _: &Version| Answer::Yes;
    let mut step = |_: Step| {};
    let mut rename = |_: &Path, _: &Path| -> io::Result<()> { unreachable!() };
    let mut point = |top: &Path, version: &str| crate::upgrade::releases::point(top, version);
    let mut world = World {
        exe,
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
        host: &Cask,
        temp: setup.scratch.0.clone(),
        language: Language::English,
    };
    let said = flow::run(&plain(), &mut world);
    assert_eq!(
        said,
        Said::PackageManager(Channel::Cask, "brew upgrade --cask miyu-agent-desktop")
    );
    assert!(setup.net.asked.borrow().is_empty(), "不上网");
    let lines = Language::English.upgrade(&said);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("brew upgrade --cask miyu-agent-desktop")),
        "{lines:?}"
    );
}
