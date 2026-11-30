//! 换文件：解开新的压缩包、查一遍、和装着的那一份对换。
//!
//! 换法照目录里的每一样逐个改名（不整个目录改名）：Windows 上跑着的 `miyu.exe` 删不掉、但改得了名，整个目录却改不了名。
//! 旧的那几样挪进安装目录里的 `.miyu-old-<旧版本>/`，新的挪进来；中途哪一步出错，照反方向挪回去，留着旧的不动。挪完删
//! `.miyu-old-…`，删不掉的（Windows 上跑着的那个程序）留到下一次 `miyu upgrade` 开头再删（[`tidy`]）。
//! `install.toml` 和这几个暂存目录不动。
//!
//! 换哪几样照安装目录的第一层分（施工 RL-4补3，评审 11-05 定）：Miyu 自己的整样换，是新压缩包第一层有的每一样，再加上一张固定的
//! 名单（[`OWNED`]、[`PROGRAMS_OWNED`]：以后新版去掉某个程序，旧的那份也清得掉）；第一层别的东西原样留着，交回名字给人说一句。
//! `resources/` 整个换，放在里面的东西照样没了：帮助页里写着安装目录别放自己的东西。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::marker::{Bundle, MARKER};

/// 暂存新版的目录（在安装目录里，和它同一块盘，挪的时候只是改名）。
pub(crate) const STAGE: &str = ".miyu-upgrade";

/// 挪出来的旧版放在这个名字开头的目录里。
pub(crate) const OLD: &str = ".miyu-old-";

/// 安装目录第一层一定归 Miyu 的（程序另算，[`PROGRAMS_OWNED`]）：新版没带也照样换掉、清掉。
const OWNED: [&str; 4] = [
    "resources",
    "LICENSE",
    "README.txt",
    "THIRD-PARTY-LICENSES.txt",
];

/// 一定归 Miyu 的程序（不带 `.exe`）：以后新版拿掉的，旧的那份也清掉。
const PROGRAMS_OWNED: [&str; 6] = [
    "miyu",
    "miyu-tui",
    "miyu-web",
    "miyu-sandbox",
    "miyu-extract",
    "miyu-watchdog",
];

/// 核心的程序（不带 `.exe`），新版里一定要有：Unix 上多一个看门的 `miyu-watchdog`（施工 LW-28，核心照它看着自己起的子进程）。
#[cfg(unix)]
const CORE_PROGRAMS: &[&str] = &["miyu", "miyu-sandbox", "miyu-extract", "miyu-watchdog"];
/// 同上：Windows 上核心进作业对象，没有看门的小程序。
#[cfg(not(unix))]
const CORE_PROGRAMS: &[&str] = &["miyu", "miyu-sandbox", "miyu-extract"];

/// 新版里一定要有的程序（不带 `.exe`）：只有核心的那一份是核心的几个，终端版多一个终端界面 `miyu-tui`。终端版不再带网页
/// （施工 UP-6，核心 RL-8），所以不要求 `miyu-web`；装着的旧版里的那一份照 [`PROGRAMS_OWNED`] 清掉。
pub(crate) fn wanted(bundle: Bundle) -> Vec<&'static str> {
    let mut programs = CORE_PROGRAMS.to_vec();
    if bundle == Bundle::Agent {
        programs.push("miyu-tui");
    }
    programs
}

/// 解开 `archive` 到 `into`：`.zip` 照 zip，别的照 tar.gz；两种都不许写到目录外面。
pub(crate) fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    let file = fs::File::open(archive).map_err(|error| error.to_string())?;
    if archive.extension().is_some_and(|ext| ext == "zip") {
        zip::ZipArchive::new(file)
            .and_then(|mut zip| zip.extract(into))
            .map_err(|error| error.to_string())
    } else {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
        tar.set_preserve_permissions(true);
        tar.unpack(into).map_err(|error| error.to_string())
    }
}

/// 新版的目录 `top` 缺了什么：这一份要的程序（[`wanted`]）、`resources/`。都在的是空的。
pub(crate) fn missing(top: &Path, exe: &str, bundle: Bundle) -> Vec<String> {
    let mut missing: Vec<String> = wanted(bundle)
        .iter()
        .map(|program| format!("{program}{exe}"))
        .filter(|name| !top.join(name).is_file())
        .collect();
    if !top.join("resources").is_dir() {
        missing.push("resources/".to_string());
    }
    missing
}

/// 安装目录 `dir` 第一层的东西分两份，照名字排：要换掉的（`owned` 认的）、原样留着的（不是 Miyu 的）。标记文件、暂存、挪出来
/// 的旧版两份都不算。
fn current(dir: &Path, owned: &dyn Fn(&str) -> bool) -> io::Result<(Vec<String>, Vec<String>)> {
    let (mut outgoing, mut kept) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name == MARKER || name == STAGE || name.starts_with(OLD) {
            continue;
        }
        match owned(&name) {
            true => outgoing.push(name),
            false => kept.push(name),
        }
    }
    outgoing.sort();
    kept.sort();
    Ok((outgoing, kept))
}

/// 换好以后：旧版挪去了哪（删掉了的没有）、原样留着的不是 Miyu 的那几样。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Swapped {
    /// 删不掉、留着的旧版目录。
    pub(crate) left: Option<PathBuf>,
    /// 安装目录第一层原样留着的（不是 Miyu 的），照名字排。
    pub(crate) kept: Vec<String>,
}

/// 把 `dir` 里归 Miyu 的东西换成 `top` 里的：旧的挪进 `old`，新的挪进来，最后删 `old`；不是 Miyu 的原样留着。`exe` 是程序名的
/// 后缀（Windows 上 `.exe`）。`rename` 是挪一样东西（真跑的是 [`fs::rename`]，测试换成会在某一步出错的）。出错的照反方向挪回去，
/// 交回哪一步、系统的原话。
pub(crate) fn swap(
    dir: &Path,
    top: &Path,
    old: &Path,
    exe: &str,
    rename: &mut dyn FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<Swapped, (String, String)> {
    let failed = |step: &str, error: io::Error| (step.to_string(), error.to_string());
    let mut incoming = Vec::new();
    for entry in fs::read_dir(top).map_err(|error| failed("read", error))? {
        incoming.push(
            entry
                .map_err(|error| failed("read", error))?
                .file_name()
                .to_string_lossy()
                .into_owned(),
        );
    }
    incoming.sort();
    let owned = |name: &str| {
        incoming.iter().any(|one| one == name)
            || OWNED.contains(&name)
            || PROGRAMS_OWNED
                .iter()
                .any(|program| format!("{program}{exe}") == name)
    };
    let (outgoing, kept) = current(dir, &owned).map_err(|error| failed("read", error))?;
    fs::create_dir(old).map_err(|error| failed("move-old", error))?;
    let mut moved_out = Vec::new();
    let mut moved_in = Vec::new();
    let result = (|| {
        for name in &outgoing {
            rename(&dir.join(name), &old.join(name)).map_err(|error| failed("move-old", error))?;
            moved_out.push(name.clone());
        }
        for name in &incoming {
            rename(&top.join(name), &dir.join(name)).map_err(|error| failed("move-new", error))?;
            moved_in.push(name.clone());
        }
        Ok(())
    })();
    if let Err(error) = result {
        // 挪回去：新的退回暂存，旧的放回原处。这一步再出错只能留着，报原来那一步。
        for name in moved_in.iter().rev() {
            if fs::rename(dir.join(name), top.join(name)).is_err() {
                // 挪不回去：留在原处，人看得到。
            }
        }
        for name in moved_out.iter().rev() {
            if fs::rename(old.join(name), dir.join(name)).is_err() {
                // 同上。
            }
        }
        if fs::remove_dir(old).is_err() {
            // 没挪回去的还在里面：留着。
        }
        return Err(error);
    }
    Ok(Swapped {
        left: fs::remove_dir_all(old).err().map(|_| old.to_path_buf()),
        kept,
    })
}

/// 删掉上一次留下的旧版目录（`.miyu-old-…`）和没删干净的暂存；删不掉的不管。
pub(crate) fn tidy(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let leftover = name.starts_with(OLD) || name == STAGE;
        if leftover && fs::remove_dir_all(entry.path()).is_err() {
            // 还在用（Windows 上跑着的程序）：下次再删。
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
