//! 头的版本（施工 RL-6）：只改那一段的那一行、别的一字不差；数组段、别的段里的 version 不算；读得出；没有的说没有。演练号时
//! 包清单的最低核心版本跟着盖（施工 RD-20）。

use super::*;

const TUI: &str = "[package]\nname = \"miyu-tui\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nfoo = { version = \"1\" }\n\n[[bin]]\nname = \"miyu-tui\"\n";
const WEB: &str = "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nlicense = \"AGPL\"\nversion = \"0.1.0\"\r\n\n[workspace.dependencies]\nserde = { version = \"1\" }\n";

#[test]
fn only_the_version_line_of_that_section_changes() {
    let tui = stamped(TUI, "package", "2026.11.0-rc.3").expect("有那一行");
    assert_eq!(
        tui,
        TUI.replace("version = \"0.1.0\"", "version = \"2026.11.0-rc.3\"")
    );
    let web = stamped_web();
    assert_eq!(
        web,
        WEB.replace(
            "version = \"0.1.0\"\r\n",
            "version = \"2026.11.0-rc.3\"\r\n"
        ),
        "换行照原样"
    );
    assert_eq!(stamped(TUI, "workspace.package", "x"), None, "没有这一段");
    assert_eq!(
        stamped("[package]\nname = \"a\"\n", "package", "x"),
        None,
        "这一段没有 version"
    );
    assert_eq!(
        stamped(
            "[package]\nversion = \"1\"\nversion = \"2\"\n",
            "package",
            "x"
        )
        .as_deref(),
        Some("[package]\nversion = \"x\"\nversion = \"2\"\n"),
        "只改头一行"
    );
}

fn stamped_web() -> String {
    stamped(WEB, "workspace.package", "2026.11.0-rc.3").expect("有那一行")
}

#[test]
fn the_version_is_read_from_that_section_only() {
    assert_eq!(version_in(TUI, "package").as_deref(), Some("0.1.0"));
    assert_eq!(
        version_in(WEB, "workspace.package").as_deref(),
        Some("0.1.0")
    );
    assert_eq!(version_in(WEB, "package"), None);
    assert_eq!(
        version_in("[[package]]\nversion = \"9\"\n", "package"),
        None,
        "数组段不算"
    );
}

/// 演练号时包清单里的最低核心版本 `miyu` 也盖成演练号（施工 RD-20）：不盖的话打出来的核心比它低、拒收自己带的头。
/// `Cargo.toml` 不碰 `miyu`；没写 `miyu` 的包清单不加。
#[test]
fn a_rehearsal_also_stamps_the_core_floor_in_a_package_manifest() {
    let manifest = "[package]\nversion = \"2026.12.0\"\n# 最低核心版本\nmiyu = \"2026.12.0\"\nprefix = \"tui\"\n";
    let place = |file| Place {
        file,
        section: "package",
    };
    assert_eq!(
        rehearsed(manifest, &place("tui/package.toml"), "2026.12.0-rc.12").as_deref(),
        Some(
            "[package]\nversion = \"2026.12.0-rc.12\"\n# 最低核心版本\nmiyu = \"2026.12.0-rc.12\"\nprefix = \"tui\"\n"
        )
    );
    let cargo = "[package]\nversion = \"2026.12.0\"\nmiyu = \"keep\"\n";
    assert_eq!(
        rehearsed(cargo, &place("Cargo.toml"), "2026.12.0-rc.12").as_deref(),
        Some("[package]\nversion = \"2026.12.0-rc.12\"\nmiyu = \"keep\"\n"),
        "Cargo.toml 只盖 version"
    );
    assert_eq!(
        rehearsed(
            "[package]\nversion = \"1\"\n",
            &place("webui/package.toml"),
            "x"
        )
        .as_deref(),
        Some("[package]\nversion = \"x\"\n"),
        "没写 miyu 的不加"
    );
}

#[test]
fn only_rc_versions_are_rehearsals() {
    assert!(rehearsal("2026.11.0-rc.1"));
    assert!(!rehearsal("2026.11.0"));
}

#[test]
fn a_formal_version_must_match_every_place() {
    let dir = std::env::temp_dir().join(format!("miyu-stamp-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("tui")).expect("建得了");
    std::fs::write(dir.join("Cargo.toml"), TUI.replace("0.1.0", "2026.11.0")).expect("写得进");
    std::fs::write(
        dir.join("tui/package.toml"),
        "[package]\nid = \"tui\"\nversion = \"0.1.0\"\n",
    )
    .expect("写得进");
    let refused = head("tui", &dir, "2026.11.0").expect_err("包清单还是 0.1.0");
    assert!(
        refused.contains("tui/package.toml") && refused.contains("0.1.0"),
        "{refused}"
    );
    std::fs::write(
        dir.join("tui/package.toml"),
        "[package]\nid = \"tui\"\nversion = \"2026.11.0\"\n",
    )
    .expect("写得进");
    assert_eq!(head("tui", &dir, "2026.11.0"), Ok(()));
    assert!(head("nobody", &dir, "2026.11.0").is_err(), "不认识的头");
    std::fs::remove_dir_all(&dir).expect("删得了");
}

/// 托盘进了 `heads.toml`（施工 RL-8）：钉着的每个头都有写着版本的地方，演练号才盖得全。
#[test]
fn every_pinned_head_has_its_places() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask 在仓库根下面");
    let text = std::fs::read_to_string(root.join(crate::heads::PATH)).expect("读得了");
    let pins = crate::heads::pins(&text).expect("写法对");
    for pin in &pins {
        assert!(
            PLACES.iter().any(|(head, _)| *head == pin.id),
            "{} 没写在 PLACES 里",
            pin.id
        );
    }
    assert_eq!(pins.len(), PLACES.len());
}
