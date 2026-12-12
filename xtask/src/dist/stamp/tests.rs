//! 头的版本校验（施工 IR-0）：组件自身多处版本必须一致，但允许与核心版本号不同；
//! 核心版本必须满足包清单声明的最低核心版本 `miyu`；演练号仅按需放宽 `miyu` 下限，不改写组件自身版本。

use super::*;

const TUI: &str = "[package]\nname = \"miyu-tui\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nfoo = { version = \"1\" }\n\n[[bin]]\nname = \"miyu-tui\"\n";
const WEB: &str = "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nlicense = \"AGPL\"\nversion = \"0.1.0\"\r\n\n[workspace.dependencies]\nserde = { version = \"1\" }\n";

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("miyu-stamp-{name}-{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("清得了残留临时目录");
    }
    std::fs::create_dir_all(&dir).expect("建得了临时目录");
    dir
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

#[test]
fn rehearsal_only_relaxes_miyu_floor_without_touching_component_version() {
    let manifest = "[package]\nversion = \"2026.12.3\"\n# 最低核心版本\nmiyu = \"2026.12.0\"\nprefix = \"tui\"\n";
    let place = |file| Place {
        file,
        section: "package",
    };
    assert_eq!(
        rehearsed_floor(manifest, &place("tui/package.toml"), "2026.12.0-rc.12").as_deref(),
        Some(
            "[package]\nversion = \"2026.12.3\"\n# 最低核心版本\nmiyu = \"2026.12.0-rc.12\"\nprefix = \"tui\"\n"
        ),
        "只放宽 miyu 下限，组件自己的 version 保持不变"
    );
    assert_eq!(
        rehearsed_floor(
            "[package]\nversion = \"2026.12.3\"\nmiyu = \"keep\"\n",
            &place("Cargo.toml"),
            "2026.12.0-rc.12"
        ),
        None,
        "Cargo.toml 不动"
    );
    assert_eq!(
        rehearsed_floor(
            "[package]\nversion = \"2026.12.3\"\n",
            &place("webui/package.toml"),
            "2026.12.0-rc.12"
        ),
        None,
        "没写 miyu 的不加"
    );
}

#[test]
fn only_rc_versions_are_rehearsals() {
    assert!(rehearsal("2026.11.0-rc.1"));
    assert!(!rehearsal("2026.11.0"));
    assert_eq!(base_version("2026.12.0-rc.3"), "2026.12.0");
    assert_eq!(base_version("2026.12.0"), "2026.12.0");
}

#[test]
fn independent_component_version_is_accepted_when_consistent_and_core_fits() {
    let dir = temp_dir("independent");
    std::fs::create_dir_all(dir.join("tui")).expect("建得了");
    std::fs::write(dir.join("Cargo.toml"), TUI.replace("0.1.0", "2026.12.3")).expect("写得进");
    std::fs::write(
        dir.join("tui/package.toml"),
        "[package]\nversion = \"2026.12.3\"\nmiyu = \"2026.12.0\"\n",
    )
    .expect("写得进");

    // 核心 2026.12.0 搭载更高补丁号的组件 2026.12.3，且满足最低核心版本 2026.12.0：通过。
    assert_eq!(head("tui", &dir, "2026.12.0"), Ok(()));
    // 核心升到下个月 2027.1.0，继续搭载 2026.12.3 的组件：通过。
    assert_eq!(head("tui", &dir, "2027.1.0"), Ok(()));
    // 核心 2026.11.0 低于组件要求的最低核心版本 2026.12.0：拒绝。
    let too_old = head("tui", &dir, "2026.11.0").expect_err("核心版本太旧");
    assert!(
        too_old.contains("2026.12.0") && too_old.contains("2026.11.0"),
        "{too_old}"
    );
    assert!(head("nobody", &dir, "2026.12.0").is_err(), "不认识的头");
    std::fs::remove_dir_all(&dir).expect("删得了");
}

#[test]
fn inconsistent_versions_within_one_head_are_rejected() {
    let dir = temp_dir("inconsistent");
    std::fs::create_dir_all(dir.join("tui")).expect("建得了");
    std::fs::write(dir.join("Cargo.toml"), TUI.replace("0.1.0", "2026.12.3")).expect("写得进");
    std::fs::write(
        dir.join("tui/package.toml"),
        "[package]\nversion = \"2026.12.0\"\nmiyu = \"2026.12.0\"\n",
    )
    .expect("写得进");

    let refused = head("tui", &dir, "2026.12.0").expect_err("Cargo.toml 与 package.toml 不一致");
    assert!(
        refused.contains("tui/package.toml") && refused.contains("2026.12.0"),
        "{refused}"
    );
    std::fs::remove_dir_all(&dir).expect("删得了");
}

#[test]
fn rehearsal_keeps_component_version_and_relaxes_floor_when_base_fits() {
    let dir = temp_dir("rehearsal");
    std::fs::create_dir_all(dir.join("webui")).expect("建得了");
    std::fs::write(dir.join("Cargo.toml"), WEB.replace("0.1.0", "2026.12.8")).expect("写得进");
    std::fs::write(
        dir.join("webui/package.toml"),
        "[package]\nversion = \"2026.12.8\"\nmiyu = \"2026.12.0\"\n",
    )
    .expect("写得进");

    assert_eq!(head("webui", &dir, "2026.12.0-rc.2"), Ok(()));
    let cargo = std::fs::read_to_string(dir.join("Cargo.toml")).expect("读得了");
    assert_eq!(
        version_in(&cargo, "workspace.package").as_deref(),
        Some("2026.12.8"),
        "演练号不篡改 Cargo.toml 的组件版本"
    );
    let manifest = std::fs::read_to_string(dir.join("webui/package.toml")).expect("读得了");
    assert_eq!(
        version_in(&manifest, "package").as_deref(),
        Some("2026.12.8"),
        "演练号不篡改 package.toml 的组件版本"
    );
    assert_eq!(
        key_in(&manifest, "package", "miyu").as_deref(),
        Some("2026.12.0-rc.2"),
        "基础正式号满足时，仅临时放宽清单中的 miyu 下限"
    );

    // 基础正式号都不满足的演练号（2026.11.0-rc.1 < 2026.12.0）必须拒绝。
    std::fs::write(
        dir.join("webui/package.toml"),
        "[package]\nversion = \"2026.12.8\"\nmiyu = \"2026.12.0\"\n",
    )
    .expect("写得进");
    assert!(head("webui", &dir, "2026.11.0-rc.1").is_err());
    std::fs::remove_dir_all(&dir).expect("删得了");
}

/// 托盘进了 `heads.toml`（施工 RL-8）：钉着的每个头都有写着版本的地方。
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
