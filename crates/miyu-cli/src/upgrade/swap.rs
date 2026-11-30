//! 新版的压缩包：解开、查一遍缺什么（施工 RL-4；UP-8 起换法挪到 `releases.rs`：新版整份解进 `releases/<版本>/`，换 `current`，不再
//! 逐样对换）。

use std::fs;
use std::path::Path;

use super::marker::Bundle;

/// 核心的程序（不带 `.exe`），新版里一定要有：Unix 上多一个看门的 `miyu-watchdog`（施工 LW-28，核心照它看着自己起的子进程）。
#[cfg(unix)]
const CORE_PROGRAMS: &[&str] = &["miyu", "miyu-sandbox", "miyu-extract", "miyu-watchdog"];
/// 同上：Windows 上核心进作业对象，没有看门的小程序。
#[cfg(not(unix))]
const CORE_PROGRAMS: &[&str] = &["miyu", "miyu-sandbox", "miyu-extract"];

/// 新版里一定要有的程序（不带 `.exe`）：只有核心的那一份是核心的几个，终端版多一个终端界面 `miyu-tui`。终端版不再带网页
/// （施工 UP-6，核心 RL-8），所以不要求 `miyu-web`。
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

#[cfg(test)]
pub(crate) mod tests;
