//! 头的版本（施工 RL-6，主人定过四个头同一个版本号，评审 11-07 照推荐定 A）：取到头以后、编之前，照核心的版本对头。
//!
//! - 核心是演练号（`<版本>-rc.N`，发版流程在 CI 机器上把工作区临时改成标签里的版本，RL-2补2）：头的几处版本也临时改成它，再在头
//!   的检出里跑一次 `cargo metadata` 把锁文件跟着刷新（后面带 `--locked` 的编译才不拒），不提交。三个分包、一体包里的程序都自报
//!   同一个 rc 号，`miyu upgrade` 照标签找得到、核得上。
//! - 核心是正式号：头的几处版本要和它一样，不一样的当场停下，先把 `heads.toml` 钉到定了号的提交。
//!
//! 几处照 TOML 的段找 `version = "…"` 那一行（[`PLACES`]），改的只有那一行，别的一个字节不动。演练号时头的包清单里
//! 「最低核心版本」`miyu = "…"` 那一行也盖成同一个演练号（施工 RD-20）：清单写的是正式号（例如 `2026.12.0`），演练号比同号的
//! 正式号低，不盖的话打出来的核心拒收自己带的头，`dist` 停在「对着发行包录清单」（2026-12-06 用 `-rc.98` 试打包撞上）。

use std::path::Path;

use super::fetch::{head_cargo, status};

/// 一个头里写着版本的一处：文件（相对检出）、在哪一段。
pub(super) struct Place {
    pub(super) file: &'static str,
    pub(super) section: &'static str,
}

/// 每个头写着版本的几处：终端的 `[package]`、网页工作区的 `[workspace.package]`，加上各自包清单的 `[package]`；托盘只有
/// `Cargo.toml` 的 `[package]`（施工 RL-8：它不是软件包，没有包清单；打 msi、dmg 时的 `tauri.conf.json` 归打安装包的任务）。
pub(super) const PLACES: [(&str, &[Place]); 3] = [
    (
        "tui",
        &[
            Place {
                file: "Cargo.toml",
                section: "package",
            },
            Place {
                file: "tui/package.toml",
                section: "package",
            },
        ],
    ),
    (
        "webui",
        &[
            Place {
                file: "Cargo.toml",
                section: "workspace.package",
            },
            Place {
                file: "webui/package.toml",
                section: "package",
            },
        ],
    ),
    (
        "applet",
        &[Place {
            file: "Cargo.toml",
            section: "package",
        }],
    ),
];

/// 核心的版本是不是演练号。
pub(super) fn rehearsal(version: &str) -> bool {
    version.contains("-rc.")
}

/// 照核心的版本 `version` 对编号 `id`、检出在 `dir` 的头：演练号的盖上、刷新锁文件；正式号的查一遍。
///
/// # Errors
///
/// 哪一处读不了、写不进、没有 `version`；正式号时头的版本和核心的不一样；刷新锁文件失败。
pub(super) fn head(id: &str, dir: &Path, version: &str) -> Result<(), String> {
    let places = PLACES
        .iter()
        .find(|(head, _)| *head == id)
        .map(|(_, places)| *places)
        .ok_or_else(|| format!("不认识的头 {id}：dist/stamp.rs 的 PLACES 里没有它"))?;
    for place in places {
        let path = dir.join(place.file);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("读不了 {}：{error}", path.display()))?;
        if rehearsal(version) {
            let stamped = rehearsed(&text, place, version).ok_or_else(|| {
                format!("{} 的 [{}] 里没有 version", path.display(), place.section)
            })?;
            std::fs::write(&path, stamped)
                .map_err(|error| format!("写不进 {}：{error}", path.display()))?;
            continue;
        }
        let found = version_in(&text, place.section)
            .ok_or_else(|| format!("{} 的 [{}] 里没有 version", path.display(), place.section))?;
        if found != version {
            return Err(format!(
                "头 {id} 的 {}（[{}]）版本是 {found}，核心是 {version}：四个头同一个版本号，先把 heads.toml 钉到定了号的提交",
                place.file, place.section
            ));
        }
    }
    if rehearsal(version) {
        status(
            head_cargo(dir)
                .args(["metadata", "--format-version", "1"])
                .stdout(std::process::Stdio::null()),
        )?;
    }
    Ok(())
}

/// 演练号盖在一处上：那一段的 `version` 换成演练号；是包清单（`package.toml`）的，那一段写了最低核心版本 `miyu` 的也换成它
/// （施工 RD-20），没写的不加。那一段没有 `version` 的没有。
pub(super) fn rehearsed(text: &str, place: &Place, version: &str) -> Option<String> {
    let stamped = stamped(text, place.section, version)?;
    if !place.file.ends_with("package.toml") {
        return Some(stamped);
    }
    Some(stamped_key(&stamped, place.section, "miyu", version).unwrap_or(stamped))
}

/// `text` 里 `[section]` 那一段的 `version = "…"` 换成 `version`；那一段没有的没有。
pub(super) fn stamped(text: &str, section: &str, version: &str) -> Option<String> {
    stamped_key(text, section, "version", version)
}

/// `text` 里 `[section]` 那一段头一行 `<key> = "…"` 换成 `value`；那一段没有的没有。
fn stamped_key(text: &str, section: &str, key: &str, value: &str) -> Option<String> {
    let start = format!("{key} = \"");
    let mut current = String::new();
    let mut done = false;
    let mut out = String::with_capacity(text.len() + value.len());
    for line in text.split_inclusive('\n') {
        if let Some(name) = header(line) {
            current = name.to_string();
        } else if !done && current == section && line.trim_start().starts_with(&start) {
            let ending = &line[line.trim_end_matches(['\r', '\n']).len()..];
            out.push_str(&format!("{key} = \"{value}\"{ending}"));
            done = true;
            continue;
        }
        out.push_str(line);
    }
    done.then_some(out)
}

/// `text` 里 `[section]` 那一段的 `version`。
pub(super) fn version_in(text: &str, section: &str) -> Option<String> {
    let mut current = "";
    for line in text.lines() {
        if let Some(name) = header(line) {
            current = name;
        } else if current == section
            && let Some(rest) = line.trim_start().strip_prefix("version = \"")
        {
            return rest.split_once('"').map(|(value, _)| value.to_string());
        }
    }
    None
}

/// 一行是段的标题的，段名：`[name]` 是 `name`，数组段 `[[name]]` 是 `[name]`（和哪一段都对不上）；别的行没有。
fn header(line: &str) -> Option<&str> {
    let line = line.trim();
    Some(line.strip_prefix('[')?.strip_suffix(']')?.trim())
}

#[cfg(test)]
mod tests;
