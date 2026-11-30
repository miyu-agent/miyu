//! 托盘的零件包、桌面版暂存目录（施工 RL-8）：照假的程序和检出搭，再用查包那一边的查法查一遍，两边说的是同一个样子。

use std::fs;

use super::super::CORE;
use super::super::check::desktop::{contents, part_contents};
use super::super::heads_build::{Checkouts, Web};
use super::*;

/// 测试的临时目录，用完删掉。
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("xtask-applet-{name}-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("清得掉上次留下的");
        }
        fs::create_dir_all(&dir).expect("建得了");
        Scratch(dir)
    }

    fn put(&self, file: &str, text: &str) -> PathBuf {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("有上一级")).expect("建得了");
        fs::write(&path, text).expect("写得进");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("临时目录没删掉：{error}");
        }
    }
}

/// 照 Linux 的写法搭（程序不带 `.exe`）：查包照目标系统认后缀，Windows 上跑测试也一样。
const TARGET: &str = "linux-x86_64";

const TEMPLATE: &str =
    "[Desktop Entry]\nCategories={{categories}}\nExec={{exec}}\nIcon={{icon}}\nName=Miyu\n";

/// 托盘仓库的检出：许可证、图标、桌面文件的模板。
fn applet_checkout(scratch: &Scratch) -> PathBuf {
    scratch.put("applet/LICENSE", "agpl");
    scratch.put("applet/THIRD-PARTY-LICENSES.txt", "applet notices");
    for size in ICONS {
        scratch.put(&format!("applet/icons/{size}.png"), size);
    }
    scratch.put(&format!("applet/{DESKTOP_TEMPLATE}"), TEMPLATE);
    scratch.0.join("applet")
}

#[test]
fn the_desktop_entry_is_filled_like_the_old_deb() {
    let entry = desktop_entry(TEMPLATE).unwrap();
    assert!(entry.contains("\nExec=miyu-applet\n"), "{entry}");
    assert!(entry.contains("\nIcon=miyu-applet\n"), "{entry}");
    assert!(entry.contains("Categories=Utility;\n"), "{entry}");
    let left = desktop_entry("Exec={{exec}}\nX={{new}}\n").unwrap_err();
    assert!(left.contains("没填的空"), "{left}");
}

#[test]
fn only_linux_gets_the_applet_part() {
    assert!(part_wanted("linux-x86_64") && part_wanted("linux-aarch64"));
    assert!(!part_wanted("macos-aarch64") && !part_wanted("windows-x86_64"));
    assert_eq!(
        part_name("2026.11.0-rc.6", "linux-aarch64"),
        "miyu-applet-2026.11.0-rc.6-linux-aarch64"
    );
}

#[test]
fn the_applet_part_is_laid_out_like_usr() {
    let scratch = Scratch::new("part");
    let checkout = applet_checkout(&scratch);
    let program = scratch.put("build/miyu-applet", "applet program");
    let dir = scratch.0.join("out/miyu-applet-1.0.0-linux-x86_64");
    stage_part(&checkout, &program, &dir).unwrap();
    assert_eq!(part_contents(&dir).unwrap(), Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(dir.join("share/icons/hicolor/128x128/apps/miyu-applet.png")).unwrap(),
        "128x128"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(dir.join("bin/miyu-applet"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    assert!(
        stage_part(&checkout, &program, &dir)
            .unwrap_err()
            .contains("已经有了")
    );
    // 多一样、桌面文件没填好，查包都报。
    scratch.put("out/miyu-applet-1.0.0-linux-x86_64/share/stray.txt", "x");
    scratch.put(
        "out/miyu-applet-1.0.0-linux-x86_64/share/applications/miyu-applet.desktop",
        TEMPLATE,
    );
    let found = part_contents(&dir).unwrap();
    assert!(
        found.iter().any(|one| one.contains("share/stray.txt")),
        "{found:?}"
    );
    assert!(found.iter().any(|one| one.contains("没填好")), "{found:?}");
}

#[test]
fn a_template_with_an_unknown_blank_stops_the_part() {
    let scratch = Scratch::new("blank");
    let checkout = applet_checkout(&scratch);
    scratch.put(
        &format!("applet/{DESKTOP_TEMPLATE}"),
        "Exec={{exec}}\nX={{new}}\n",
    );
    let program = scratch.put("build/miyu-applet", "applet program");
    let said = stage_part(&checkout, &program, &scratch.0.join("out/x")).unwrap_err();
    assert!(said.contains("没填的空"), "{said}");
}

/// 一份编好、取好的假东西：核心仓库（`repo/`）、程序（`build/`）、网页的包文件夹（`web/`，带 `bin/`）、托盘的检出。
fn built(scratch: &Scratch) -> Built {
    scratch.put("repo/LICENSE", "agpl");
    scratch.put("repo/THIRD-PARTY-LICENSES.txt", "core notices\n");
    scratch.put("repo/LICENSES/Apache-2.0.txt", "apache");
    scratch.put("repo/resources/core/a.md", "a");
    let core_programs = CORE
        .iter()
        .map(|name| scratch.put(&format!("build/{name}"), name))
        .collect();
    for file in [
        "package.toml",
        "LICENSE",
        "THIRD-PARTY-LICENSES.txt",
        "pages/index.html",
        "bin/miyu-web",
    ] {
        scratch.put(&format!("web/{file}"), file);
    }
    Built {
        version: "1.0.0".to_string(),
        target: TARGET.to_string(),
        work: scratch.0.join("dist"),
        core_programs,
        tui_program: scratch.put("build/miyu-tui", "tui"),
        tui_package: Vec::new(),
        web: Web {
            binary: scratch.put("build/miyu-web", "web"),
            stage: scratch.0.join("web"),
        },
        applet_program: scratch.put("build/miyu-applet", "applet"),
        heads: Checkouts {
            tui: scratch.0.join("tui"),
            web: scratch.0.join("web-checkout"),
            applet: applet_checkout(scratch),
        },
        resources: scratch.0.join("repo/resources"),
        resource_files: vec![PathBuf::from("core/a.md")],
        root: scratch.0.join("repo"),
        core_notices: "core notices\n".to_string(),
        core_licenses: vec![PathBuf::from("LICENSES/Apache-2.0.txt")],
    }
}

fn checked(scratch: &Scratch, dir: &Path) -> Vec<String> {
    contents(
        &scratch.0.join("repo"),
        dir,
        TARGET,
        &[PathBuf::from("resources/core/a.md")],
        &[PathBuf::from("LICENSES/Apache-2.0.txt")],
    )
    .unwrap()
}

#[test]
fn the_desktop_stage_has_core_web_applet_and_three_licenses() {
    let scratch = Scratch::new("desktop");
    let built = built(&scratch);
    let dir = desktop(&built).unwrap();
    assert_eq!(dir, scratch.0.join("dist/stage/desktop-linux-x86_64"));
    assert_eq!(checked(&scratch, &dir), Vec::<String>::new());
    let text = |file: &str| fs::read_to_string(dir.join(file)).unwrap();
    assert_eq!(text("miyu-applet"), "applet");
    assert_eq!(text("miyu-web"), "web");
    assert_eq!(
        text("resources/packages/webui/pages/index.html"),
        "pages/index.html"
    );
    assert!(!dir.join("resources/packages/webui/bin").exists());
    assert!(!dir.join("miyu-tui").exists());
    assert_eq!(text("licenses/miyu/LICENSES/Apache-2.0.txt"), "apache");
    assert_eq!(
        text("licenses/miyu-applet/THIRD-PARTY-LICENSES.txt"),
        "applet notices"
    );
    // 再搭一次照样搭得起来：上一次的先删掉。
    assert_eq!(desktop(&built).unwrap(), dir);
}

/// 一种弄坏法：名字、怎么弄坏（相对暂存目录）、报出来的话里该有什么。
type Case = (&'static str, fn(&Path), &'static str);

#[test]
fn every_desktop_stage_mistake_is_named() {
    let cases: [Case; 6] = [
        (
            "applet",
            |d| fs::remove_file(d.join("miyu-applet")).unwrap(),
            "少了程序 miyu-applet",
        ),
        (
            "tui",
            |d| fs::write(d.join("miyu-tui"), "x").unwrap(),
            "不该带 miyu-tui",
        ),
        (
            "bin",
            |d| {
                fs::create_dir_all(d.join("resources/packages/webui/bin")).unwrap();
                fs::write(d.join("resources/packages/webui/bin/miyu-web"), "x").unwrap();
            },
            "bin/ 不该有",
        ),
        (
            "index",
            |d| fs::remove_file(d.join("resources/packages/webui/pages/index.html")).unwrap(),
            "少了 resources/packages/webui/pages/index.html",
        ),
        (
            "core-license",
            |d| fs::write(d.join("licenses/miyu/LICENSE"), "mit").unwrap(),
            "licenses/miyu/LICENSE 和仓库的不一样",
        ),
        (
            "applet-license",
            |d| fs::remove_file(d.join("licenses/miyu-applet/LICENSE")).unwrap(),
            "少了 licenses/miyu-applet/LICENSE",
        ),
    ];
    for (name, spoil, said) in cases {
        let scratch = Scratch::new(&format!("spoil-{name}"));
        let dir = desktop(&built(&scratch)).unwrap();
        spoil(&dir);
        let found = checked(&scratch, &dir);
        assert!(
            found.iter().any(|one| one.contains(said)),
            "{name}：{found:?}"
        );
    }
}

/// macOS、Windows 的桌面版带终端（全家桶，主人 2026-11-30 晚定）：程序、包文件夹、许可证都照终端版的样子放进去；Linux 的不带。
#[test]
fn the_desktop_stage_brings_the_terminal_outside_linux() {
    assert!(desktop_has_tui("macos-aarch64") && desktop_has_tui("windows-x86_64"));
    assert!(!desktop_has_tui("linux-x86_64") && !desktop_has_tui("linux-aarch64"));
    let scratch = Scratch::new("desktop-tui");
    let mut built = built(&scratch);
    built.target = "windows-x86_64".to_string();
    built.tui_package = vec![
        (
            scratch.put("tui/tui/package.toml", "tui manifest"),
            PathBuf::from("package.toml"),
        ),
        (
            scratch.put("tui/LICENSE", "tui license"),
            PathBuf::from("LICENSE"),
        ),
        (
            scratch.put("tui/THIRD-PARTY-LICENSES.txt", "tui notices"),
            PathBuf::from("THIRD-PARTY-LICENSES.txt"),
        ),
    ];
    let dir = desktop(&built).unwrap();
    assert_eq!(dir, scratch.0.join("dist/stage/desktop-windows-x86_64"));
    let text = |file: &str| fs::read_to_string(dir.join(file)).unwrap();
    assert_eq!(text("miyu-tui"), "tui");
    assert_eq!(text("resources/packages/tui/package.toml"), "tui manifest");
    assert_eq!(
        text("licenses/miyu-tui/THIRD-PARTY-LICENSES.txt"),
        "tui notices"
    );
    assert_eq!(text("miyu-applet"), "applet");
}
