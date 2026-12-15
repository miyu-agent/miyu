//! 不跑 nfpm 的那几步：读命令行、版本和文件名的写法、找零件、解零件、填 nfpm 和 pacman 的模板（施工 RL-9）。

use std::io::Write;

use super::*;

/// 仓库根目录。
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask 在仓库根下")
        .to_path_buf()
}

/// 临时目录，用完删。
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("xtask-linux-{name}-{}", std::process::id()));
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

/// 打一个 tar.gz：里面一层 `top/`，放 `files`（相对 `top` 的路径、内容）。
fn tarball(path: &Path, top: &str, files: &[(&str, &str)]) {
    let file = fs::File::create(path).unwrap();
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        file,
        flate2::Compression::fast(),
    ));
    for (inside, body) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, format!("{top}/{inside}"), body.as_bytes())
            .unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap().flush().unwrap();
}

const VERSION: &str = "2026.11.0-rc.6";

/// 一份零件目录：`arches` 这几种架构各四份。
fn dist(scratch: &Scratch, arches: &[&str]) -> PathBuf {
    let dist = scratch.0.join("dist");
    fs::create_dir_all(&dist).unwrap();
    for arch in arches {
        let core = format!("miyu-core-{VERSION}-linux-{arch}");
        tarball(
            &dist.join(format!("{core}.tar.gz")),
            &core,
            &[("miyu", arch), ("LICENSE", "agpl")],
        );
        let applet = format!("miyu-applet-{VERSION}-linux-{arch}");
        tarball(
            &dist.join(format!("{applet}.tar.gz")),
            &applet,
            &[("bin/miyu-applet", "a")],
        );
        for head in ["tui", "webui"] {
            tarball(
                &dist.join(format!("{head}-{VERSION}-linux-{arch}.tar.gz")),
                head,
                &[("package.toml", head)],
            );
        }
        // 别的系统、终端版的压缩包在旁边，不碍事。
        fs::write(
            dist.join(format!("miyu-{VERSION}-linux-{arch}.tar.gz")),
            "x",
        )
        .unwrap();
    }
    dist
}

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| (*arg).to_string()).collect()
}

#[test]
fn the_command_line_wants_a_tag_and_the_parts() {
    let parsed = options(&words(&["v2026.11.0-rc.6", "--dist", "d", "--next"])).unwrap();
    assert_eq!(
        parsed,
        Options {
            version: VERSION.to_string(),
            dist: PathBuf::from("d"),
            out: None,
            nfpm: "nfpm".to_string(),
            next: true,
        }
    );
    assert!(
        options(&words(&["2026.11.0", "--dist", "d"]))
            .unwrap_err()
            .contains("v<版本>")
    );
    assert!(options(&words(&["v1"])).unwrap_err().contains("用法"));
    assert!(
        options(&words(&["v1", "--dist", "d", "--x"]))
            .unwrap_err()
            .contains("不认识")
    );
}

#[test]
fn versions_put_the_rc_before_the_release_and_names_keep_the_tag() {
    assert_eq!(package_version("2026.11.0-rc.6", false), "2026.11.0~rc.6");
    assert_eq!(package_version("2026.11.0", false), "2026.11.0");
    assert_eq!(package_version("2026.11.0-rc.6", true), "2026.11.0~rc.6.1");
    assert_eq!(
        file_name("miyu-agent", VERSION, "any", "deb"),
        "miyu-agent-2026.11.0-rc.6-linux-any.deb"
    );
    assert_eq!(
        file_name("miyu-core", VERSION, "aarch64", "rpm"),
        "miyu-core-2026.11.0-rc.6-linux-aarch64.rpm"
    );
    assert_eq!(
        install_toml("deb"),
        "# Miyu 的 deb 包装的：miyu upgrade 照 channel 认装法。\nchannel = \"deb\"\n"
    );
}

#[test]
fn the_parts_are_found_per_arch_and_unpacked_by_kind() {
    let scratch = Scratch::new("parts");
    let dist = dist(&scratch, &["x86_64"]);
    assert_eq!(found_arches(&dist, VERSION), vec![("x86_64", "amd64")]);
    let files = part_files(&dist, VERSION, &[("x86_64", "")]).unwrap();
    assert_eq!(files.len(), 4, "{files:?}");
    let parts = scratch.0.join("work/x86_64");
    stage_parts(&dist, VERSION, "x86_64", &parts).unwrap();
    for (file, body) in [
        ("core/miyu", "x86_64"),
        ("applet/bin/miyu-applet", "a"),
        ("tui/package.toml", "tui"),
        ("webui/package.toml", "webui"),
        ("install-rpm.toml", &install_toml("rpm")),
    ] {
        assert_eq!(
            fs::read_to_string(parts.join(file)).unwrap(),
            body,
            "{file}"
        );
    }
    assert!(!parts.join("raw").exists());
    stage_parts(&dist, VERSION, "x86_64", &parts).expect("再来一次照样解得开");
    // 少了网页、多了一份终端，都报。
    fs::remove_file(dist.join(format!("webui-{VERSION}-linux-x86_64.tar.gz"))).unwrap();
    let said = part_files(&dist, VERSION, &[("x86_64", "")]).unwrap_err();
    assert!(said.contains("webui-<版本>-linux-x86_64.tar.gz"), "{said}");
    fs::write(dist.join("tui-0.0.1-linux-x86_64.tar.gz"), "x").unwrap();
    let said = part_files(&dist, VERSION, &[("x86_64", "")]).unwrap_err();
    assert!(said.contains("正好一份 tui-"), "{said}");
}

#[test]
fn every_nfpm_template_fills_for_both_formats() {
    let options = options(&words(&["v2026.11.0-rc.6", "--dist", "d"])).unwrap();
    let meta = PackageMeta {
        core_version: VERSION.to_string(),
        tui_version: "2026.11.2".to_string(),
        tui_min_core: "2026.11.0".to_string(),
        webui_version: "2026.11.3".to_string(),
        webui_min_core: "2026.11.0".to_string(),
    };
    for (name, _) in PACKAGES {
        let template = read(&root().join(format!("packaging/linux/nfpm/{name}.yaml"))).unwrap();
        for format in FORMATS {
            let values = nfpm_values(
                &options,
                name,
                &meta,
                "arm64",
                Path::new("/w/aarch64"),
                Path::new("/r"),
                format,
            );
            let text = fill(&template, &values).unwrap_or_else(|error| panic!("{name}：{error}"));
            assert!(text.contains(&format!("\nname: {name}\n")), "{text}");
            let expected_ver = package_version(meta.raw_version(name), false);
            assert!(
                text.contains(&format!(
                    "version: \"{expected_ver}\"\nversion_schema: none\n"
                )),
                "{text}"
            );
            if template.contains("\"@PARTS@/install-@CHANNEL@.toml\"") {
                assert!(
                    text.contains(&format!("/w/aarch64/install-{format}.toml")),
                    "{text}"
                );
            }
        }
    }
    // 施工 IR-3（阶段一/二）：分包改为最低核心版本（>=）并声明对旧一体包的带上限接管；
    // 桌面版在此阶段仍保留一体包形态（阶段三再切为无载荷元包）。
    let tui = read(&root().join("packaging/linux/nfpm/miyu-tui.yaml")).unwrap();
    assert!(
        tui.contains("- miyu-core (>= @MIN_CORE_VERSION@)")
            && tui.contains("- miyu-core >= @MIN_CORE_VERSION@")
    );
    for split in ["miyu-core", "miyu-webui", "miyu-applet"] {
        let yaml = read(&root().join(format!("packaging/linux/nfpm/{split}.yaml"))).unwrap();
        assert!(
            yaml.contains("\ndeb:\n  breaks:\n    - miyu-agent-desktop (<< 2026.13.0)\n")
                && yaml.contains("replaces:\n      - miyu-agent-desktop (<< 2026.13.0)")
                && yaml.contains("conflicts:\n      - miyu-agent-desktop < 2026.13.0"),
            "{split} 缺少对旧一体包的带上限接管声明：{yaml}"
        );
    }
    let desktop = read(&root().join("packaging/linux/nfpm/miyu-agent-desktop.yaml")).unwrap();
    assert!(desktop.contains("conflicts:") && desktop.contains("replaces:"));
    // 桌面文件的名字不能改：系统通知认它。
    let applet = read(&root().join("packaging/linux/nfpm/miyu-applet.yaml")).unwrap();
    assert!(applet.contains("dst: /usr/share/applications/miyu-applet.desktop"));
    assert!(desktop.contains("dst: /usr/share/applications/miyu-applet.desktop"));
}

/// nfpm 的 `overrides.<格式>` 只收这几样（nfpm 的 `Overridables`）；`breaks` 这类 deb 独有的字段写进去，nfpm 当场拒收
/// （施工 IR-3：试打包在 `field breaks not found in type nfpm.Overridables` 上停下）。
#[test]
fn nfpm_overrides_only_use_fields_nfpm_accepts_there() {
    const ACCEPTED: [&str; 8] = [
        "depends",
        "recommends",
        "suggests",
        "conflicts",
        "replaces",
        "provides",
        "contents",
        "scripts",
    ];
    for (name, _) in PACKAGES {
        let template = read(&root().join(format!("packaging/linux/nfpm/{name}.yaml"))).unwrap();
        let mut in_overrides = false;
        for line in template.lines() {
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let indent = line.len() - line.trim_start().len();
            if indent == 0 {
                in_overrides = line == "overrides:";
                continue;
            }
            if in_overrides && indent == 4 {
                let key = line.trim().trim_end_matches(':');
                assert!(
                    ACCEPTED.contains(&key),
                    "{name}.yaml 的 overrides 里写了 nfpm 不认的 {key}"
                );
            }
        }
    }
}

#[test]
fn the_pacman_packages_are_filled_from_the_part_hashes() {
    let scratch = Scratch::new("pacman");
    let dist = dist(&scratch, &["x86_64", "aarch64"]);
    let out = scratch.0.join("out");
    let arches = found_arches(&dist, VERSION);
    let mut options = options(&words(&["v2026.11.0-rc.6", "--dist", "d"])).unwrap();
    options.dist = dist.clone();
    let min_cores = vec![
        ("tui", "2026.11.0".to_string()),
        ("webui", "2026.11.0".to_string()),
    ];
    let written = pacman(&root(), &options, &arches, &out, &min_cores).unwrap();
    assert_eq!(written.len(), PACMAN.len());
    let core = fs::read_to_string(out.join("pacman/miyu-core/PKGBUILD")).unwrap();
    let hash = hex(&Sha256::digest(
        fs::read(dist.join(format!("miyu-core-{VERSION}-linux-aarch64.tar.gz"))).unwrap(),
    ));
    assert!(
        core.contains(&format!("sha256sums_aarch64=('{hash}')")),
        "{core}"
    );
    assert!(core.contains("channel = \"pacman\""), "{core}");
    assert!(core.contains("pkgver=2026.11.0rc6\n"), "{core}");
    options.next = true;
    pacman(&root(), &options, &arches, &out, &min_cores).unwrap();
    let tui = fs::read_to_string(out.join("pacman/miyu-tui/PKGBUILD")).unwrap();
    assert!(tui.contains("pkgver=2026.11.0rc6.1\n"), "{tui}");
    assert!(tui.contains("'miyu-core>=2026.11.0.1'"), "{tui}");
    assert!(
        tui.contains("_version=2026.11.0-rc.6\n"),
        "零件的文件名不变：{tui}"
    );
}

/// 本机只打了一种架构：另一种的哈希写 SKIP，照样填得全（发版时由 `release.yml` 数个数守着）。
#[test]
fn a_missing_arch_is_skipped_in_the_pacman_templates() {
    let scratch = Scratch::new("one-arch");
    let dist = dist(&scratch, &["x86_64"]);
    let out = scratch.0.join("out");
    let arches = found_arches(&dist, VERSION);
    let mut options = options(&words(&["v2026.11.0-rc.6", "--dist", "d"])).unwrap();
    options.dist = dist;
    pacman(&root(), &options, &arches, &out, &[]).unwrap();
    let core = fs::read_to_string(out.join("pacman/miyu-core/PKGBUILD")).unwrap();
    assert!(core.contains("sha256sums_aarch64=('SKIP')"), "{core}");
    assert!(!core.contains("sha256sums_x86_64=('SKIP')"), "{core}");
}

/// 已发布的 2026.12.0、2026.12.1 里 `miyu upgrade` 拼系统包文件名的规则，照抄自
/// `git show v2026.12.1:crates/miyu-cli/src/upgrade/system.rs` 的 `file_name`（v2026.12.0 相同）：版本一律是核心版本，
/// 终端版虚包 `miyu-agent` 的架构写 `any`。装着这两版的用户升级时只认这种名字，在 SHA256SUMS 里找不到就不升级。
fn released_upgrader_file_name(
    package: &str,
    core_version: &str,
    arch: &str,
    suffix: &str,
) -> String {
    let arch = if package == "miyu-agent" { "any" } else { arch };
    format!("{package}-{core_version}-linux-{arch}.{suffix}")
}

/// 终端、网页独立发版（版本和核心不同）时，Release 里六个系统包三种格式的文件名仍要让已发布的旧升级器找得到（施工 IR-3）。
#[test]
fn release_file_names_stay_findable_by_the_released_upgrader() {
    let meta = PackageMeta {
        core_version: "2026.12.2".to_string(),
        tui_version: "2026.12.3".to_string(),
        tui_min_core: "2026.12.0".to_string(),
        webui_version: "2026.12.4".to_string(),
        webui_min_core: "2026.12.0".to_string(),
    };
    let mut published = Vec::new();
    for (arch, _) in ARCHES {
        for (name, per_arch) in PACKAGES {
            let arch = if per_arch { arch } else { "any" };
            for format in FORMATS {
                published.push(release_file_name(name, &meta, arch, format));
            }
        }
    }
    for (arch, _) in ARCHES {
        for (name, _) in PACKAGES {
            for suffix in ["deb", "rpm"] {
                let wanted = released_upgrader_file_name(name, &meta.core_version, arch, suffix);
                let same: Vec<&String> = published
                    .iter()
                    .filter(|one| {
                        one.starts_with(&format!("{name}-")) && one.ends_with(&format!(".{suffix}"))
                    })
                    .filter(|one| {
                        !one.starts_with("miyu-agent-desktop-") || name == "miyu-agent-desktop"
                    })
                    .collect();
                assert!(
                    published.contains(&wanted),
                    "旧升级器找 {wanted}，Release 里这个包是 {same:?}"
                );
            }
        }
    }
    // pacman 的文件名在 makepkg.sh 里起：照核心版本（脚本收到的 <版本>）。
    let makepkg = read(&root().join("packaging/linux/makepkg.sh")).unwrap();
    assert!(
        makepkg
            .contains(r#"mv "${built}" "${OUT}/${name}-${VERSION}-linux-${suffix}.pkg.tar.zst""#),
        "makepkg.sh 的 pacman 包要照核心版本起名"
    );
}
