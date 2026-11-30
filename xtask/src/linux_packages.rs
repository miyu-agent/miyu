//! `cargo xtask linux-packages <标签> --dist <零件目录> [--out <目录>] [--nfpm <程序>] [--next]`（施工 RL-9，打包施工单 v2
//! 第四节）：照 `cargo xtask dist` 打的 Linux 零件，打 Release 里的 deb、rpm，摆好 pacman 包的模板。
//!
//! 1. 在 `--dist` 里找每种 Linux 架构的四份零件：`miyu-core-<版本>-linux-<架构>.tar.gz`、`tui-…`、`webui-…`、
//!    `miyu-applet-<版本>-linux-<架构>.tar.gz`（有核心那一份的架构才打，一种都没有的报错），解进 `<out>/work/<架构>/` 的
//!    `core/`、`tui/`、`webui/`、`applet/`，旁边写 `install-deb.toml`、`install-rpm.toml`。
//! 2. 填 `packaging/linux/nfpm/<包>.yaml`（[`PACKAGES`]），交给 nfpm 打 `<包>-<版本>-linux-<架构>.deb`、`.rpm`；终端版虚包
//!    `miyu-agent` 只打一份，架构写 `any`。版本照 deb、rpm 都认的写法（[`package_version`]：`-` 换成 `~`）。
//! 3. 照零件的哈希填 `packaging/aur/<包>/PKGBUILD.in`（和 AUR 共用一份模板，`@CHANNEL@` 填 `pacman`），放在
//!    `<out>/pacman/<包>/PKGBUILD`。在 Arch 的容器里由 `packaging/linux/makepkg.sh` 打：源文件照 `.SRCINFO` 从零件目录拷进来，
//!    makepkg 见到已经在的就不下载，所以 Release 还没公开也打得了。
//!
//! `--next` 打升级测试用的下一版：包的版本在后面加 `.1`（deb、rpm、pacman 都排在原来的后面），零件、文件名里的版本不变，放在
//! `<out>` 下面，测试从这一版升上去。`--nfpm` 不写的照 PATH 找 `nfpm`。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use sha2::{Digest, Sha256};

use crate::dist::check::unpack;
use crate::packaging::{PACMAN, Release, fill, hex};

/// 打 deb、rpm 的包：包名、分不分架构（`false` 的是不分架构的虚包，只打一份）。
pub(crate) const PACKAGES: [(&str, bool); 6] = [
    ("miyu-core", true),
    ("miyu-tui", true),
    ("miyu-webui", true),
    ("miyu-applet", true),
    ("miyu-agent", false),
    ("miyu-agent-desktop", true),
];

/// Linux 的两种架构和 nfpm 的写法。
pub(crate) const ARCHES: [(&str, &str); 2] = [("x86_64", "amd64"), ("aarch64", "arm64")];

/// deb、rpm 两种。
const FORMATS: [&str; 2] = ["deb", "rpm"];

/// 命令行。
#[derive(Debug, PartialEq, Eq)]
struct Options {
    version: String,
    dist: PathBuf,
    out: Option<PathBuf>,
    nfpm: String,
    next: bool,
}

/// `cargo xtask linux-packages …`。
pub fn run(root: &Path, target_dir: Option<PathBuf>, args: &[String]) -> ExitCode {
    match packages(root, target_dir, args) {
        Ok(written) => {
            for path in written {
                println!("打好了 {}", path.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("linux-packages：{error}");
            ExitCode::FAILURE
        }
    }
}

fn packages(
    root: &Path,
    target_dir: Option<PathBuf>,
    args: &[String],
) -> Result<Vec<PathBuf>, String> {
    let options = options(args)?;
    let out = match &options.out {
        Some(out) => out.clone(),
        None => target_dir
            .ok_or("没写 --out，也找不到 cargo 的 target 目录")?
            .join("linux-packages")
            .join(format!("v{}", options.version)),
    };
    let arches = found_arches(&options.dist, &options.version);
    if arches.is_empty() {
        return Err(format!(
            "{} 里没有 miyu-core-{}-linux-<架构>.tar.gz",
            options.dist.display(),
            options.version
        ));
    }
    let mut written = Vec::new();
    for &(arch, nfpm_arch) in &arches {
        let parts = out.join("work").join(arch);
        stage_parts(&options.dist, &options.version, arch, &parts)?;
        for (name, per_arch) in PACKAGES {
            let (arch, nfpm_arch) = match per_arch {
                true => (arch, nfpm_arch),
                // 虚包只打一份，用第一种架构的零件拿许可证。
                false if arch == arches[0].0 => ("any", "all"),
                false => continue,
            };
            for format in FORMATS {
                let config = out
                    .join("nfpm")
                    .join(format!("{name}-{arch}-{format}.yaml"));
                let template = read(
                    &root
                        .join("packaging/linux/nfpm")
                        .join(format!("{name}.yaml")),
                )?;
                let values = nfpm_values(&options, nfpm_arch, &parts, root, format);
                write(
                    &config,
                    &fill(&template, &values).map_err(|e| format!("{name}.yaml：{e}"))?,
                )?;
                let target = out.join(file_name(name, &options.version, arch, format));
                say(&format!("打 {}", target.display()));
                status(
                    Command::new(&options.nfpm)
                        .args(["package", "--packager", format, "--config"])
                        .arg(&config)
                        .arg("--target")
                        .arg(&target),
                )?;
                written.push(target);
            }
        }
    }
    written.extend(pacman(root, &options, &arches, &out)?);
    Ok(written)
}

/// 填 nfpm 模板的值。
fn nfpm_values(
    options: &Options,
    nfpm_arch: &str,
    parts: &Path,
    root: &Path,
    format: &str,
) -> Vec<(String, String)> {
    vec![
        ("ARCH".to_string(), nfpm_arch.to_string()),
        (
            "VERSION".to_string(),
            package_version(&options.version, options.next),
        ),
        ("PARTS".to_string(), slashed(parts)),
        ("REPO".to_string(), slashed(root)),
        ("CHANNEL".to_string(), format.to_string()),
    ]
}

/// 填 pacman 包的模板，放进 `<out>/pacman/<包>/PKGBUILD`；交回写好的几份。
fn pacman(
    root: &Path,
    options: &Options,
    arches: &[(&str, &str)],
    out: &Path,
) -> Result<Vec<PathBuf>, String> {
    let mut sums = String::new();
    for name in part_files(&options.dist, &options.version, arches)? {
        let bytes = fs::read(options.dist.join(&name))
            .map_err(|error| format!("{}：{error}", options.dist.join(&name).display()))?;
        sums.push_str(&format!("{}  {name}\n", hex(&Sha256::digest(&bytes))));
    }
    let release = Release::read(&options.version, sums.as_bytes())?;
    let mut written = Vec::new();
    for (name, part) in PACMAN {
        let template = read(&root.join(format!("packaging/aur/{name}/PKGBUILD.in")))?;
        let mut values = release.values(part, "pacman")?;
        // 零件目录里没有的架构（本机只打了一种时）：哈希写 SKIP，makepkg.sh 也跳过那一种。发版时四十九个文件的个数守着。
        for (arch, _) in ARCHES
            .iter()
            .filter(|(arch, _)| !arches.iter().any(|(found, _)| found == arch))
        {
            for prefix in ["", "CORE_", "WEBUI_", "APPLET_"] {
                values.push((
                    format!("{prefix}SHA256_LINUX_{}", arch.to_ascii_uppercase()),
                    "SKIP".to_string(),
                ));
            }
        }
        if options.next {
            for (key, value) in &mut values {
                if key.ends_with("PKGVER") {
                    value.push_str(".1");
                }
            }
        }
        let filled =
            fill(&template, &values).map_err(|error| format!("{name} 的 PKGBUILD：{error}"))?;
        let path = out.join("pacman").join(name).join("PKGBUILD");
        write(&path, &filled)?;
        written.push(path);
    }
    Ok(written)
}

/// deb、rpm 包的版本：`-` 换成 `~`（`2026.11.0-rc.6` 写成 `2026.11.0~rc.6`，排在 `2026.11.0` 前面）；`next` 的后面加 `.1`。
pub(crate) fn package_version(version: &str, next: bool) -> String {
    let base = version.replace('-', "~");
    match next {
        true => format!("{base}.1"),
        false => base,
    }
}

/// 发布的文件名：`<包>-<版本>-linux-<架构>.<格式>`（虚包的架构是 `any`）；版本照发版标签的写法，不带 `~`。
pub(crate) fn file_name(name: &str, version: &str, arch: &str, format: &str) -> String {
    format!("{name}-{version}-linux-{arch}.{format}")
}

/// `dist` 里有核心那一份的架构。
fn found_arches(dist: &Path, version: &str) -> Vec<(&'static str, &'static str)> {
    ARCHES
        .into_iter()
        .filter(|(arch, _)| {
            dist.join(format!("miyu-core-{version}-linux-{arch}.tar.gz"))
                .is_file()
        })
        .collect()
}

/// `arches` 这几种架构的四份零件的文件名（终端、网页照自己的版本，各找正好一份）。
pub(crate) fn part_files(
    dist: &Path,
    version: &str,
    arches: &[(&str, &str)],
) -> Result<Vec<String>, String> {
    let names: Vec<String> = fs::read_dir(dist)
        .map_err(|error| format!("{}：{error}", dist.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let mut files = Vec::new();
    for (arch, _) in arches {
        let suffix = format!("-linux-{arch}.tar.gz");
        files.push(format!("miyu-core-{version}{suffix}"));
        files.push(format!("miyu-applet-{version}{suffix}"));
        for head in ["tui", "webui"] {
            let found: Vec<&String> = names
                .iter()
                .filter(|name| name.starts_with(&format!("{head}-")) && name.ends_with(&suffix))
                .collect();
            match found.as_slice() {
                [one] => files.push((*one).clone()),
                _ => {
                    return Err(format!(
                        "{} 里该有正好一份 {head}-<版本>{suffix}，有 {found:?}",
                        dist.display()
                    ));
                }
            }
        }
    }
    for name in &files {
        if !dist.join(name).is_file() {
            return Err(format!("{} 里没有 {name}", dist.display()));
        }
    }
    Ok(files)
}

/// 把 `arch` 的四份零件解进 `parts`（上一次的先删掉）：`core/`、`tui/`、`webui/`、`applet/`，旁边写两份 `install.toml`。
fn stage_parts(dist: &Path, version: &str, arch: &str, parts: &Path) -> Result<(), String> {
    if parts.exists() {
        fs::remove_dir_all(parts).map_err(|error| format!("{}：{error}", parts.display()))?;
    }
    let files = part_files(dist, version, &[(arch, "")])?;
    let raw = parts.join("raw");
    for (file, kind) in files.iter().zip(["core", "applet", "tui", "webui"]) {
        let into = raw.join(kind);
        fs::create_dir_all(&into).map_err(|error| format!("{}：{error}", into.display()))?;
        unpack(&dist.join(file), &into)?;
        let top: Vec<PathBuf> = fs::read_dir(&into)
            .map_err(|error| format!("{}：{error}", into.display()))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        let [top] = top.as_slice() else {
            return Err(format!("{file} 里该只有一层目录，有 {top:?}"));
        };
        fs::rename(top, parts.join(kind)).map_err(|error| format!("{}：{error}", top.display()))?;
    }
    fs::remove_dir_all(&raw).map_err(|error| format!("{}：{error}", raw.display()))?;
    for format in FORMATS {
        write(
            &parts.join(format!("install-{format}.toml")),
            &install_toml(format),
        )?;
    }
    Ok(())
}

/// 系统包装的 `install.toml`：`miyu upgrade` 照 `channel` 认装法（打包施工单 v2 第一节第 3 条）。
pub(crate) fn install_toml(channel: &str) -> String {
    format!(
        "# Miyu 的 {channel} 包装的：miyu upgrade 照 channel 认装法。\nchannel = \"{channel}\"\n"
    )
}

fn options(args: &[String]) -> Result<Options, String> {
    let usage = "用法：cargo xtask linux-packages <标签> --dist <零件目录> [--out <目录>] [--nfpm <程序>] [--next]";
    let mut tag = None;
    let mut dist = None;
    let mut out = None;
    let mut nfpm = "nfpm".to_string();
    let mut next = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--dist" => dist = Some(PathBuf::from(rest.next().ok_or(usage)?)),
            "--out" => out = Some(PathBuf::from(rest.next().ok_or(usage)?)),
            "--nfpm" => nfpm = rest.next().ok_or(usage)?.clone(),
            "--next" => next = true,
            other if tag.is_none() && !other.starts_with("--") => tag = Some(other.to_string()),
            other => return Err(format!("不认识的参数 {other}；{usage}")),
        }
    }
    let tag: String = tag.ok_or(usage)?;
    let version = tag
        .strip_prefix('v')
        .filter(|rest| !rest.is_empty())
        .ok_or_else(|| format!("标签要是 v<版本>，写的是 {tag}"))?
        .to_string();
    Ok(Options {
        version,
        dist: dist.ok_or(usage)?,
        out,
        nfpm,
        next,
    })
}

/// 路径写进 YAML：一律 `/`。
fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn say(what: &str) {
    println!("== {what}");
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}：{error}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}：{error}", parent.display()))?;
    }
    fs::write(path, text).map_err(|error| format!("{}：{error}", path.display()))
}

/// 跑完要成功。
fn status(command: &mut Command) -> Result<(), String> {
    let done = command
        .status()
        .map_err(|error| format!("{command:?} 起不来（{error}）"))?;
    match done.success() {
        true => Ok(()),
        false => Err(format!("{command:?} 没成功（{done}）")),
    }
}

#[cfg(test)]
mod tests;
