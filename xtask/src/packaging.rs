//! `cargo xtask packaging <标签> --sums <SHA256SUMS> [--out <目录>]`（施工 RL-5，设计 `60-系统源分包.md` 第二节、第五节；施工 RL-9
//! 改）：照一次发布的 `SHA256SUMS` 填系统源的模板，填出能发的 AUR `PKGBUILD`、Homebrew formula。
//!
//! - AUR 只发 `miyu-core`、`miyu-tui`、`miyu-agent`（终端版）、`miyu-agent-desktop`（桌面版）四个（主人 2026-11-30 定 D-5）；
//!   Homebrew 是 formula `miyu-core`、`miyu-tui`、`miyu-agent`（终端版）和 cask `miyu-agent-desktop`（dmg 里的 `Miyu.app`，施工 RL-12）；
//!   `miyu-webui`、`miyu-applet` 的模板只给 Release 里的 pacman 包用（`cargo xtask linux-packages`，[`PACMAN`]）。AUR 和 Release
//!   共用一份模板，只有 `@CHANNEL@` 不同：这里填 `aur`，`linux-packages` 填 `pacman`。
//! - 模板在 `packaging/aur/<包>/PKGBUILD.in`、`packaging/homebrew/<包>.rb.in`；
//! - 占位：`@VERSION@` 核心的版本（发版标签去掉 `v`，下载地址照它）、`@PKG_VERSION@` 这个包自己的版本（终端、网页照压缩包名里
//!   写的，同它们自己的清单）、`@PKGVER@` 同 `@PKG_VERSION@` 照 AUR 的写法（[`pkgver`]：pacman 的 pkgver 不许有 `-`，
//!   `2026.11.0-rc.1` 写成 `2026.11.0rc1`，照样排在 `2026.11.0` 前面，施工 VR-1）、`@RELEASE_PKGVER@` 核心版本的 pkgver（零件依赖
//!   同一版的核心）、`@SHA256_<系统>@` 这个包那一种系统的压缩包的哈希、`@SHA256_SUMS@` 这份 `SHA256SUMS` 自己的哈希（Homebrew 的
//!   合集 formula 拿它当下载）、`@CHANNEL@`；桌面版用三份零件，另有 `@CORE_…@`、`@WEBUI_…@`、`@APPLET_…@` 开头的同样几个，
//!   还有 `@DMG_SHA256@`（macOS 的 dmg 的哈希，cask 用）；
//! - 填完还有 `@…@` 的、终端网页几种系统写的版本不一样的，都报错、不写。
//!
//! `SHA256SUMS` 照本地的一份读：发版那天先 `gh release download` 下来、`miyu-index verify-sums` 核过签名再交给这里。放在
//! `--out`，不写的放 cargo 的 target 目录下的 `packaging/<标签>/`。`.SRCINFO` 要 `makepkg --printsrcinfo` 出，在 Arch 上做。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sha2::{Digest, Sha256};

/// 出系统源的几种系统（Windows 没有，设计 60 第五节第 3 条），和占位里的写法。
const TARGETS: [(&str, &str); 3] = [
    ("linux-x86_64", "LINUX_X86_64"),
    ("linux-aarch64", "LINUX_AARCH64"),
    ("macos-aarch64", "MACOS_AARCH64"),
];

/// 填一份：模板（相对 `packaging/`）、填出来放哪（相对 `--out`）、照哪个零件（`<编号>-<版本>-<系统>.tar.gz`）的版本和哈希填。
const FILES: [(&str, &str, &str); 9] = [
    (
        "aur/miyu-core/PKGBUILD.in",
        "aur/miyu-core/PKGBUILD",
        "miyu-core",
    ),
    ("aur/miyu-tui/PKGBUILD.in", "aur/miyu-tui/PKGBUILD", "tui"),
    (
        "aur/miyu-agent/PKGBUILD.in",
        "aur/miyu-agent/PKGBUILD",
        "miyu-core",
    ),
    (
        "aur/miyu-agent-desktop/PKGBUILD.in",
        "aur/miyu-agent-desktop/PKGBUILD",
        DESKTOP,
    ),
    (
        "homebrew/miyu-core.rb.in",
        "homebrew/Formula/miyu-core.rb",
        "miyu-core",
    ),
    (
        "homebrew/miyu-tui.rb.in",
        "homebrew/Formula/miyu-tui.rb",
        "tui",
    ),
    (
        "homebrew/miyu-webui.rb.in",
        "homebrew/Formula/miyu-webui.rb",
        "webui",
    ),
    (
        "homebrew/miyu-agent.rb.in",
        "homebrew/Formula/miyu-agent.rb",
        "miyu-core",
    ),
    (
        "homebrew/miyu-agent-desktop.cask.rb.in",
        "homebrew/Casks/miyu-agent-desktop.rb",
        DESKTOP,
    ),
];

/// Release 里的 pacman 包（施工 RL-9，`cargo xtask linux-packages` 用）：包名、照哪个零件填。模板是 `aur/<包名>/PKGBUILD.in`。
pub(crate) const PACMAN: [(&str, &str); 6] = [
    ("miyu-core", "miyu-core"),
    ("miyu-tui", "tui"),
    ("miyu-webui", "webui"),
    ("miyu-applet", "miyu-applet"),
    ("miyu-agent", "miyu-core"),
    ("miyu-agent-desktop", DESKTOP),
];

/// 桌面版：照核心、网页、托盘三份零件填（占位带 `CORE_`、`WEBUI_`、`APPLET_` 开头）。
pub(crate) const DESKTOP: &str = "miyu-agent-desktop";

/// 桌面版用的三份零件和它们占位的开头（阶段一/二保留桌面一体包模板所需）。
const DESKTOP_PARTS: [(&str, &str); 3] = [
    ("CORE", "miyu-core"),
    ("WEBUI", "webui"),
    ("APPLET", "miyu-applet"),
];

/// `cargo xtask packaging <标签> --sums <SHA256SUMS> [--out <目录>]`。
pub fn run(root: &Path, target_dir: Option<PathBuf>, args: &[String]) -> ExitCode {
    match packaging(root, target_dir, args) {
        Ok(written) => {
            for path in written {
                println!("写好了 {}", path.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("packaging：{error}");
            ExitCode::FAILURE
        }
    }
}

/// 填好、写进去的文件。
fn packaging(
    root: &Path,
    target_dir: Option<PathBuf>,
    args: &[String],
) -> Result<Vec<PathBuf>, String> {
    let Options {
        tag,
        sums,
        out,
        min_core,
    } = options(args)?;
    let mut release = Release::of(&tag, &sums)?;
    for (part, version) in min_core {
        release = release.with_min_core(part, version);
    }
    let out = match out {
        Some(out) => out,
        None => target_dir
            .ok_or("没写 --out，也找不到 cargo 的 target 目录")?
            .join("packaging")
            .join(&tag),
    };
    // 先全填好，哪一份不成都不写。
    let mut ready = Vec::new();
    for (template, to, part) in FILES {
        let text = read(&root.join("packaging").join(template))?;
        let filled = fill(&text, &release.values(part, "aur")?)
            .map_err(|error| format!("{template}：{error}"))?;
        ready.push((out.join(to), filled));
    }
    ready.iter().map(|(path, text)| write(path, text)).collect()
}

/// 命令行：哪一次发布、`SHA256SUMS` 在哪、放哪。
struct Options {
    tag: String,
    sums: PathBuf,
    out: Option<PathBuf>,
    min_core: Vec<(String, String)>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let usage = "用法：cargo xtask packaging <标签> --sums <SHA256SUMS> [--out <目录>] [--min-core <零件>=<版本>]";
    let mut tag = None;
    let mut sums = None;
    let mut out = None;
    let mut min_core = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--sums" => sums = Some(PathBuf::from(rest.next().ok_or(usage)?)),
            "--out" => out = Some(PathBuf::from(rest.next().ok_or(usage)?)),
            "--min-core" => {
                let spec = rest.next().ok_or(usage)?;
                let (part, version) = spec
                    .split_once('=')
                    .filter(|(part, version)| !part.is_empty() && !version.is_empty())
                    .ok_or_else(|| format!("--min-core 要写成 <零件>=<版本>：{spec}"))?;
                min_core.push((part.to_string(), version.to_string()));
            }
            other if tag.is_none() && !other.starts_with("--") => tag = Some(other.to_string()),
            other => return Err(format!("不认识的参数 {other}；{usage}")),
        }
    }
    Ok(Options {
        tag: tag.ok_or(usage)?,
        sums: sums.ok_or(usage)?,
        out,
        min_core,
    })
}

/// 一次发布：版本、`SHA256SUMS` 里每个文件的哈希、`SHA256SUMS` 自己的哈希。
pub(crate) struct Release {
    version: String,
    sums: BTreeMap<String, String>,
    own: String,
    /// 某零件声明的最低核心版本（施工 IR-3，来自组件清单 `[package] miyu`）；没写时回落到本次核心版本。
    min_core: BTreeMap<String, String>,
}

impl Release {
    /// 标签是 `tag`（`v<版本>`）的那一次，`SHA256SUMS` 在 `sums`。
    fn of(tag: &str, sums: &Path) -> Result<Release, String> {
        let version = tag
            .strip_prefix('v')
            .filter(|rest| !rest.is_empty())
            .ok_or_else(|| format!("标签要是 v<版本>，写的是 {tag}"))?;
        let bytes = fs::read(sums).map_err(|error| format!("{}：{error}", sums.display()))?;
        Release::read(version, &bytes)
    }

    /// 读 `SHA256SUMS` 的字节（`<哈希>  <文件名>` 一行一个，`sha256sum` 的写法；二进制模式的 `*` 去掉）。
    pub(crate) fn read(version: &str, bytes: &[u8]) -> Result<Release, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "SHA256SUMS 不是 UTF-8".to_string())?;
        let mut sums = BTreeMap::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let (hash, name) = line
                .split_once(char::is_whitespace)
                .ok_or_else(|| format!("SHA256SUMS 这一行读不懂：{line}"))?;
            let name = name.trim_start().trim_start_matches('*');
            if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(format!("SHA256SUMS 这一行的哈希不对：{line}"));
            }
            sums.insert(name.to_string(), hash.to_ascii_lowercase());
        }
        Ok(Release {
            version: version.to_string(),
            sums,
            own: hex(&Sha256::digest(bytes)),
            min_core: BTreeMap::new(),
        })
    }

    /// 指定零件 `part` 声明的最低核心版本（供 AUR / pacman 模板填 `@MIN_CORE_PKGVER@`）。
    pub(crate) fn with_min_core(
        mut self,
        part: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        self.min_core.insert(part.into(), version.into());
        self
    }

    /// 零件 `part` 自己的版本：核心、托盘照发布的版本；终端、网页照压缩包名，这一次发了的几种系统要写的一样。
    fn part_version(&self, part: &str) -> Result<String, String> {
        if part == "miyu-core" || part == "miyu-applet" {
            return Ok(self.version.clone());
        }
        let mut found: Vec<String> = Vec::new();
        for (target, _) in TARGETS {
            let suffix = format!("-{target}.tar.gz");
            let version = self.sums.keys().find_map(|name| {
                let rest = name
                    .strip_prefix(&format!("{part}-"))?
                    .strip_suffix(&suffix)?;
                (!rest.is_empty()).then(|| rest.to_string())
            });
            found.extend(version);
        }
        found.dedup();
        match found.as_slice() {
            [one] => Ok(one.clone()),
            [] => Err(format!("SHA256SUMS 里没有 {part}-<版本>-<系统>.tar.gz")),
            _ => Err(format!("{part} 几种系统写的版本不一样：{found:?}")),
        }
    }

    /// 照零件 `part` 填的那几个值，`channel` 是 `install.toml` 写的装法（`aur`、`pacman`）。`SHA256SUMS` 里有的系统才有
    /// `SHA256_<系统>`：模板用到、这一次又没发的，填完剩下占位报错（施工 RL-9：托盘只有 Linux 的、`linux-packages` 只读 Linux 的）。
    pub(crate) fn values(
        &self,
        part: &str,
        channel: &str,
    ) -> Result<Vec<(String, String)>, String> {
        let min_core = self
            .min_core
            .get(part)
            .map(String::as_str)
            .unwrap_or(&self.version);
        let mut values = vec![
            ("CHANNEL".to_string(), channel.to_string()),
            ("RELEASE_PKGVER".to_string(), pkgver(&self.version)),
            ("MIN_CORE_PKGVER".to_string(), pkgver(min_core)),
        ];
        if part == DESKTOP {
            values.extend(self.own_values("miyu-core")?);
            let dmg = format!("{DESKTOP}-{}-macos-aarch64.dmg", self.version);
            if let Some(hash) = self.sums.get(&dmg) {
                values.push(("DMG_SHA256".to_string(), hash.clone()));
            }
            for (prefix, part) in DESKTOP_PARTS {
                values.extend(
                    self.own_values(part)?
                        .into_iter()
                        .map(|(key, value)| (format!("{prefix}_{key}"), value)),
                );
            }
        } else {
            values.extend(self.own_values(part)?);
            if part == "miyu-core"
                && let Ok(tui) = self.part_version("tui")
            {
                values.push(("MIN_TUI_PKGVER".to_string(), pkgver(&tui)));
            }
            if part == "miyu-applet"
                && let Ok(webui) = self.part_version("webui")
            {
                values.push(("MIN_WEBUI_PKGVER".to_string(), pkgver(&webui)));
            }
        }
        Ok(values)
    }

    /// 一份零件自己的版本、哈希。
    fn own_values(&self, part: &str) -> Result<Vec<(String, String)>, String> {
        let version = self.part_version(part)?;
        let mut values = vec![
            ("VERSION".to_string(), self.version.clone()),
            ("PKG_VERSION".to_string(), version.clone()),
            ("PKGVER".to_string(), pkgver(&version)),
            ("SHA256_SUMS".to_string(), self.own.clone()),
        ];
        for (target, key) in TARGETS {
            let name = format!("{part}-{version}-{target}.tar.gz");
            if let Some(hash) = self.sums.get(&name) {
                values.push((format!("SHA256_{key}"), hash.clone()));
            }
        }
        Ok(values)
    }
}

/// pacman 的 pkgver（施工 VR-1）：不许有 `-`，预发布照 AUR 的惯例写成紧跟的 `rc<号>`（`2026.11.0-rc.1` 写成 `2026.11.0rc1`），
/// 别的 `-` 去掉。`vercmp` 把 `rc` 排在同号的正式版前面，`rc2` 在 `rc10` 前面（数字照数比）。
pub(crate) fn pkgver(version: &str) -> String {
    version.replace("-rc.", "rc").replace('-', "")
}

/// 把模板里的 `@<名字>@` 换成值；换完还有 `@` 加大写字母的占位的报出来。
pub(crate) fn fill(template: &str, values: &[(String, String)]) -> Result<String, String> {
    let mut text = template.to_string();
    for (key, value) in values {
        text = text.replace(&format!("@{key}@"), value);
    }
    // 逐个 `@` 往后看到下一个 `@`：中间是一个以上的大写字母、数字、下划线的，是没填的占位（邮箱那种不算）。
    let mut left = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find('@') {
        let after = &rest[start + 1..];
        match after.find('@') {
            Some(end)
                if end > 0
                    && after[..end].bytes().all(|byte| {
                        byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_'
                    }) =>
            {
                left.push(after[..end].to_string());
                rest = &after[end + 1..];
            }
            _ => rest = after,
        }
    }
    match left.as_slice() {
        [] => Ok(text),
        _ => Err(format!("还有没填的占位：{left:?}")),
    }
}

/// 小写十六进制。
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}：{error}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<PathBuf, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}：{error}", parent.display()))?;
    }
    fs::write(path, text).map_err(|error| format!("{}：{error}", path.display()))?;
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests;
