//! 照一份造出来的 `SHA256SUMS` 填仓库里真的模板：填得全、版本和哈希放对地方；缺了、对不上、读不懂的报错；守着已定的
//! 「只有桌面版写 replaces」和核心、桌面版写的文件类型同 `packaging/mime/miyu.xml`。

use super::*;

/// 仓库根目录。
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask 在仓库根下")
        .to_path_buf()
}

/// 一个哈希：64 个 `digit`。
fn hash(digit: char) -> String {
    std::iter::repeat_n(digit, 64).collect()
}

/// 造一份 `SHA256SUMS`：核心 `2026.11.0-rc.1`，终端 `0.1.0`，网页 `0.2.0`；四个终端版加九份零件，Linux 两种另有托盘。哈希和名字之间
/// 一个空格（二进制模式带 `*`），`sha256sum` 两种都写。
fn sums() -> String {
    let mut lines = Vec::new();
    for (index, (target, _)) in TARGETS.iter().enumerate() {
        for (part, version, digit) in [
            ("miyu-core", "2026.11.0-rc.1", 'a'),
            ("tui", "0.1.0", 'b'),
            ("webui", "0.2.0", 'c'),
        ] {
            let digit = char::from_digit(digit.to_digit(16).unwrap() + index as u32, 16).unwrap();
            // 二进制模式的写法（`*` 打头）也认：macOS 的终端那一行这样写。
            let star = if part == "tui" && *target == "macos-aarch64" {
                "*"
            } else {
                ""
            };
            lines.push(format!(
                "{} {star}{part}-{version}-{target}.tar.gz",
                hash(digit)
            ));
        }
        lines.push(format!(
            "{}  miyu-2026.11.0-rc.1-{target}.tar.gz",
            hash('0')
        ));
        if target.starts_with("linux") {
            let digit = char::from_digit(7 + index as u32, 16).unwrap();
            lines.push(format!(
                "{}  miyu-applet-2026.11.0-rc.1-{target}.tar.gz",
                hash(digit)
            ));
        }
    }
    lines.push(format!(
        "{}  miyu-2026.11.0-rc.1-windows-x86_64.zip",
        hash('1')
    ));
    // 桌面版的 dmg（施工 RL-10），Homebrew 的 cask 照它填（施工 RL-12）。
    lines.push(format!(
        "{}  miyu-agent-desktop-2026.11.0-rc.1-macos-aarch64.dmg",
        hash('e')
    ));
    lines.join("\n") + "\n"
}

/// 临时目录，用完删。
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("xtask-packaging-{name}-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("清得掉上次留下的");
        }
        fs::create_dir_all(&dir).expect("建得了");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("临时目录没删掉：{error}");
        }
    }
}

/// 照 `text` 当 `SHA256SUMS` 跑一次，填进临时目录。
fn filled(scratch: &Scratch, text: &str) -> Result<Vec<PathBuf>, String> {
    let sums = scratch.0.join("SHA256SUMS");
    fs::write(&sums, text).expect("写得进");
    let args = [
        "v2026.11.0-rc.1".to_string(),
        "--sums".to_string(),
        sums.to_string_lossy().into_owned(),
        "--out".to_string(),
        scratch.0.join("out").to_string_lossy().into_owned(),
    ];
    packaging(&root(), None, &args)
}

fn out(scratch: &Scratch, file: &str) -> String {
    fs::read_to_string(scratch.0.join("out").join(file)).expect("填出来了")
}

#[test]
fn every_template_is_filled_with_its_own_version_and_hashes() {
    let scratch = Scratch::new("good");
    let written = filled(&scratch, &sums()).expect("填得全");
    assert_eq!(written.len(), FILES.len());
    // AUR 只发四个（D-5）：网页、托盘的模板只给 Release 里的 pacman 包用。
    assert!(!scratch.0.join("out/aur/miyu-webui").exists());
    assert!(!scratch.0.join("out/aur/miyu-applet").exists());

    let core = out(&scratch, "aur/miyu-core/PKGBUILD");
    assert!(
        core.contains("_version=2026.11.0-rc.1\npkgver=2026.11.0rc1\n"),
        "{core}"
    );
    assert!(core.contains(&format!("sha256sums_x86_64=('{}')", hash('a'))));
    assert!(core.contains(&format!("sha256sums_aarch64=('{}')", hash('b'))));
    assert!(core.contains("channel = \"aur\""), "{core}");

    let tui = out(&scratch, "aur/miyu-tui/PKGBUILD");
    assert!(
        tui.contains("_release=2026.11.0-rc.1\npkgver=0.1.0\n_version=0.1.0\n"),
        "{tui}"
    );
    assert!(
        tui.contains("'miyu-core>=2026.11.0rc1'"),
        "终端要不旧于这一版的核心（paru 按层一个个装，钉死同一版会断）：{tui}"
    );
    assert!(tui.contains(&format!("sha256sums_x86_64=('{}')", hash('b'))));

    let agent = out(&scratch, "aur/miyu-agent/PKGBUILD");
    assert!(agent.contains("pkgver=2026.11.0rc1\n"), "{agent}");
    assert!(
        agent.contains("depends=('miyu-core>=2026.11.0rc1' 'miyu-tui>=2026.11.0rc1')"),
        "终端版只依赖核心、终端：{agent}"
    );

    let desktop = out(&scratch, "aur/miyu-agent-desktop/PKGBUILD");
    assert!(
        desktop.contains("_web=0.2.0\npkgver=2026.11.0rc1\n"),
        "{desktop}"
    );
    for digit in ['a', 'c', '7'] {
        assert!(
            desktop.contains(&format!("'{}'", hash(digit))),
            "{digit}：{desktop}"
        );
    }
    assert!(
        desktop.contains(&format!("'{}'", hash('8'))),
        "托盘 aarch64：{desktop}"
    );
    assert!(desktop.contains("channel = \"aur\""), "{desktop}");

    let formula = out(&scratch, "homebrew/Formula/miyu-tui.rb");
    assert!(
        formula.contains("/download/v2026.11.0-rc.1/tui-0.1.0-macos-aarch64.tar.gz"),
        "{formula}"
    );
    assert!(formula.contains(&format!("sha256 \"{}\"", hash('d'))));
    // 桌面版的 cask：dmg 的哈希，不链 bin/miyu（施工 RL-12）。
    let cask = out(&scratch, "homebrew/Casks/miyu-agent-desktop.rb");
    assert!(
        cask.contains(&format!("sha256 \"{}\"", hash('e'))),
        "{cask}"
    );
    assert!(cask.contains("version \"2026.11.0-rc.1\""), "{cask}");
    assert!(
        cask.contains("app \"Miyu.app\"") && !cask.contains("binary "),
        "{cask}"
    );
    assert!(
        !scratch
            .0
            .join("out/homebrew/Formula/miyu-webui.rb")
            .exists()
    );
    let bundle = out(&scratch, "homebrew/Formula/miyu-agent.rb");
    let own = hex(&Sha256::digest(sums().as_bytes()));
    assert!(
        bundle.contains(&format!("sha256 \"{own}\"")),
        "合集照 SHA256SUMS 自己的哈希"
    );
    for file in written {
        let text = fs::read_to_string(&file).unwrap();
        assert!(fill(&text, &[]).is_ok(), "{} 填全了", file.display());
    }
}

/// Release 里的 pacman 包（施工 RL-9）：只有 Linux 两种的零件也填得全，`install.toml` 写 pacman。
#[test]
fn the_pacman_templates_fill_from_the_linux_parts_alone() {
    let linux: String = sums()
        .lines()
        .filter(|line| line.contains("-linux-"))
        .map(|line| format!("{line}\n"))
        .collect();
    let release = Release::read("2026.11.0-rc.1", linux.as_bytes()).unwrap();
    for (name, part) in PACMAN {
        let template = read(&root().join(format!("packaging/aur/{name}/PKGBUILD.in"))).unwrap();
        let text = fill(&template, &release.values(part, "pacman").unwrap())
            .unwrap_or_else(|error| panic!("{name}：{error}"));
        assert!(text.contains(&format!("pkgname={name}\n")), "{text}");
        if text.contains("install.toml") {
            assert!(text.contains("channel = \"pacman\""), "{name}：{text}");
        }
    }
    let applet = read(&root().join("packaging/aur/miyu-applet/PKGBUILD.in")).unwrap();
    let applet = fill(&applet, &release.values("miyu-applet", "pacman").unwrap()).unwrap();
    assert!(
        applet.contains(&format!("sha256sums_x86_64=('{}')", hash('7'))),
        "{applet}"
    );
    assert!(
        applet.contains("/releases/download/v${_version}/miyu-applet-"),
        "托盘照核心的发布下载：{applet}"
    );
}

#[test]
fn a_missing_or_mismatched_archive_stops_everything() {
    let scratch = Scratch::new("missing");
    let missing = sums().replace("tui-0.1.0-macos-aarch64", "other");
    let error = filled(&scratch, &missing).expect_err("缺了一份");
    assert!(
        error.contains("miyu-tui.rb.in") && error.contains("SHA256_MACOS_AARCH64"),
        "{error}"
    );
    let no_dmg = sums().replace("miyu-agent-desktop-2026.11.0-rc.1-macos-aarch64.dmg", "x");
    let error = filled(&scratch, &no_dmg).expect_err("没有 dmg");
    assert!(error.contains("DMG_SHA256"), "{error}");
    assert!(!scratch.0.join("out").exists(), "哪一份都不写");

    let mismatched = sums().replace("tui-0.1.0-linux-aarch64", "tui-0.1.1-linux-aarch64");
    let error = filled(&scratch, &mismatched).expect_err("版本对不上");
    assert!(error.contains("几种系统写的版本不一样"), "{error}");

    let core_missing = sums().replace(
        "miyu-core-2026.11.0-rc.1-linux-x86_64",
        "miyu-core-2026.11.0-rc.0-linux-x86_64",
    );
    let error = filled(&scratch, &core_missing).expect_err("核心那份不是这一版");
    assert!(
        error.contains("miyu-core/PKGBUILD.in") && error.contains("SHA256_LINUX_X86_64"),
        "{error}"
    );
    let applet_missing = sums().replace("miyu-applet-2026.11.0-rc.1-linux-aarch64", "x");
    let error = filled(&scratch, &applet_missing).expect_err("桌面版少了托盘");
    assert!(error.contains("APPLET_SHA256_LINUX_AARCH64"), "{error}");
}

#[test]
fn bad_sums_lines_and_tags_are_refused() {
    let scratch = Scratch::new("bad");
    let error = filled(
        &scratch,
        "nothex  miyu-core-2026.11.0-rc.1-linux-x86_64.tar.gz\n",
    )
    .expect_err("哈希不对");
    assert!(error.contains("哈希不对"), "{error}");
    let error = filled(&scratch, "justoneword\n").expect_err("读不懂");
    assert!(error.contains("读不懂"), "{error}");
    let sums = scratch.0.join("SHA256SUMS");
    let args = [
        "0.0.0".to_string(),
        "--sums".to_string(),
        sums.to_string_lossy().into_owned(),
    ];
    assert!(
        packaging(&root(), None, &args)
            .expect_err("标签没有 v")
            .contains("v<版本>")
    );
    let args = ["v1".to_string()];
    assert!(
        packaging(&root(), None, &args)
            .expect_err("没写 --sums")
            .contains("用法")
    );
}

#[test]
fn leftover_placeholders_are_named_and_emails_are_not() {
    let values = [("VERSION".to_string(), "1.0.0".to_string())];
    assert_eq!(fill("<a@b.c> @VERSION@", &values).unwrap(), "<a@b.c> 1.0.0");
    let error = fill(
        "# x <shorin@users.noreply.github.com>\nv=@VERSION@ s=@SHA256_SUMS@",
        &values,
    )
    .expect_err("剩一个");
    assert!(error.contains("SHA256_SUMS"), "{error}");
    assert!(fill("@@ and @lower@", &[]).is_ok());
}

/// 一份模板里 `name=(…)` 那一行。
fn field(text: &str, name: &str) -> String {
    text.lines()
        .find(|line| line.starts_with(&format!("{name}=(")))
        .unwrap_or_default()
        .to_string()
}

/// 过渡（施工 RL-21）：rc.6 到 rc.10 的终端界面、终端版要求核心「等于」那一版，这几个版本号由新包另外声明满足。
const TRANSITION: [&str; 5] = [
    "2026.11.0rc6",
    "2026.11.0rc7",
    "2026.11.0rc8",
    "2026.11.0rc9",
    "2026.11.0rc10",
];

#[test]
fn only_the_desktop_replaces_and_it_provides_what_it_conflicts_with() {
    for (name, _) in PACMAN {
        let text = read(&root().join(format!("packaging/aur/{name}/PKGBUILD.in"))).unwrap();
        assert_eq!(
            text.contains("\nreplaces="),
            name == DESKTOP,
            "{name}：只有桌面版写 replaces"
        );
    }
    let core = read(&root().join("packaging/aur/miyu-core/PKGBUILD.in")).unwrap();
    assert!(core.contains("\nconflicts=('miyu<2026')\n"), "{core}");
    // 核心、终端界面只为过渡声明自己名字的几个确切旧版本（施工 RL-21，issue #81），桌面版也带上核心的那几个。
    let old = |name: &str| {
        TRANSITION
            .iter()
            .map(|version| format!("'{name}={version}'"))
            .collect::<Vec<_>>()
    };
    let tui = read(&root().join("packaging/aur/miyu-tui/PKGBUILD.in")).unwrap();
    assert_eq!(
        field(&core, "provides"),
        format!("provides=({})", old("miyu-core").join(" ")),
        "{core}"
    );
    assert_eq!(
        field(&tui, "provides"),
        format!("provides=({})", old("miyu-tui").join(" ")),
        "{tui}"
    );
    let desktop = read(&root().join("packaging/aur/miyu-agent-desktop/PKGBUILD.in")).unwrap();
    for transition in old("miyu-core") {
        assert!(
            field(&desktop, "provides").contains(&transition),
            "{transition}"
        );
    }
    for part in ["miyu-core", "miyu-webui", "miyu-applet"] {
        assert!(
            field(&desktop, "provides").contains(&format!("\"{part}=${{pkgver}}\"")),
            "{part}"
        );
        assert!(
            field(&desktop, "conflicts").contains(&format!("'{part}'")),
            "{part}"
        );
        assert!(
            field(&desktop, "replaces").contains(&format!("'{part}'")),
            "{part}"
        );
    }
    for text in [&core, &desktop] {
        assert!(
            text.lines().any(|line| line.contains("install.toml")
                && line.trim_start().starts_with("printf")
                && line.contains("channel = \"@CHANNEL@\"")),
            "写 install.toml 的那一行照 @CHANNEL@ 填"
        );
    }
}

/// 去掉注释、把空白压成一个空格。
fn normalized(xml: &str) -> String {
    let mut text = xml.to_string();
    while let (Some(start), Some(end)) = (text.find("<!--"), text.find("-->")) {
        text.replace_range(start..end + 3, "");
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_core_packages_write_the_same_file_type_as_the_repository() {
    let mime = read(&root().join("packaging/mime/miyu.xml")).unwrap();
    for name in ["miyu-core", "miyu-agent-desktop"] {
        let text = read(&root().join(format!("packaging/aur/{name}/PKGBUILD.in"))).unwrap();
        let start = text.find("<<'XML'\n").expect("写了文件类型") + "<<'XML'\n".len();
        let end = start + text[start..].find("\nXML\n").expect("XML 收尾");
        assert_eq!(normalized(&text[start..end]), normalized(&mime), "{name}");
    }
}

/// pacman 的 pkgver（施工 VR-1）：预发布写成紧跟的 `rc<号>`，没有 `-`。
#[test]
fn a_pkgver_has_no_dash_and_a_tight_rc() {
    assert_eq!(pkgver("2026.11.0"), "2026.11.0");
    assert_eq!(pkgver("2026.11.0-rc.1"), "2026.11.0rc1");
    assert_eq!(pkgver("2026.12.3-rc.10"), "2026.12.3rc10");
    assert_eq!(pkgver("0.1.0-beta"), "0.1.0beta");
}

/// 填出来的 PKGBUILD 在 AUR 上、formula 和 cask 在 tap 仓库里，装的人会看到（paru 装之前给人看 PKGBUILD）：注释里不写内部的施工号、
/// 设计编号、谁哪天定的。
#[test]
fn published_templates_carry_no_internal_references() {
    let internal = ["施工", "设计 ", "主人", "评审", "打包施工单"];
    for (template, _, _) in FILES {
        let text = read(&root().join("packaging").join(template)).unwrap();
        for (number, line) in text.lines().enumerate() {
            let hit = internal.iter().find(|word| line.contains(*word));
            assert!(hit.is_none(), "{template}:{}: {line}", number + 1);
        }
    }
}

/// cask 的系统版本要写成比较式（`">= :monterey"`）：只写 `:monterey` 在一些 Homebrew 版本里是「只能装在 Monterey 上」，主人
/// 12-02 在别的系统版本上装，报 does not run on macOS versions other than Monterey。formula 里的 `depends_on macos:` 本来就是最低版本，不受影响。Homebrew 7 的 style 要改回 `:monterey`、装的时候警告比较式过时了，`test-brew.sh` 放过那一条（Homebrew/OSDependsOn）；照旧留比较式，因为国内常用的镜像（主人那台走 gitee，停在 5.1.3）跟不上新版，旧版只认比较式。哪天新版把它变成报错再改。
#[test]
fn the_cask_asks_for_a_minimum_macos_not_an_exact_one() {
    let cask = read(&root().join("packaging/homebrew/miyu-agent-desktop.cask.rb.in")).unwrap();
    let lines: Vec<&str> = cask
        .lines()
        .filter(|line| line.trim_start().starts_with("depends_on macos:"))
        .collect();
    assert!(!lines.is_empty(), "cask 要写最低系统版本");
    for line in lines {
        assert!(line.contains("\">= :"), "要写成比较式：{line}");
    }
}
