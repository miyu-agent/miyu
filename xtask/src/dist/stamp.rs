//! 头的版本校验（设计 `74-组件独立发版.md` 第三节，施工 IR-0，取代 RL-6 的强制同版本号）：
//! 取到头以后、编译之前，核对每个头自身的版本自洽与核心兼容性。
//!
//! - 正式版：不再要求头的版本号与核心一致。要求同一个头在 [`PLACES`] 里的几处 `version` 互相同步，
//!   且带包清单（`package.toml`）的头声明的最低核心版本 `miyu` 不高于当前核心版本。
//! - 演练版（`<版本>-rc.N`）：同样不改写组件自身的 `version`（也不动 `Cargo.toml` 与锁文件）。
//!   要求演练号去掉 `-rc.N` 后的基础正式号满足清单的 `miyu` 下限；若演练号本身低于该下限（例如核心为
//!   `2026.12.0-rc.1`，清单写 `miyu = "2026.12.0"`），仅临时把包清单的 `miyu` 放宽为当前演练号（延续
//!   RD-20），避免演练核心在打包自检时拒收自己携带的出厂头。

use std::path::Path;

use miyu_config::package::needs_newer;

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

/// 演练号去掉 `-rc.N` 后的基础正式号；不是演练号的原样返回。
pub(super) fn base_version(version: &str) -> &str {
    version.split_once("-rc.").map_or(version, |(base, _)| base)
}

/// 照核心版本 `core_version` 核对编号 `id`、检出在 `dir` 的头：
/// 校验该头各处 `version` 自洽且满足最低核心版本 `miyu`；演练号时按需临时放宽清单中的 `miyu` 下限，不改写组件自身版本。
///
/// # Errors
///
/// 不认识的头；哪一处读不了、写不进、缺少 `version`；同一头多处 `version` 不一致；核心版本不满足清单声明的 `miyu` 下限。
pub(super) fn head(id: &str, dir: &Path, core_version: &str) -> Result<(), String> {
    let places = PLACES
        .iter()
        .find(|(head, _)| *head == id)
        .map(|(_, places)| *places)
        .ok_or_else(|| format!("不认识的头 {id}：dist/stamp.rs 的 PLACES 里没有它"))?;

    let mut expected_head_version: Option<(&str, String)> = None;
    for place in places {
        let path = dir.join(place.file);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("读不了 {}：{error}", path.display()))?;
        let found = version_in(&text, place.section)
            .ok_or_else(|| format!("{} 的 [{}] 里没有 version", path.display(), place.section))?;
        match &expected_head_version {
            None => expected_head_version = Some((place.file, found)),
            Some((first_file, first_version)) if first_version != &found => {
                return Err(format!(
                    "头 {id} 的 {}（[{}]）版本是 {found}，与 {} 的 {first_version} 不一致",
                    place.file, place.section, first_file
                ));
            }
            Some(_) => {}
        }

        if place.file.ends_with("package.toml")
            && let Some(required) = key_in(&text, place.section, "miyu")
        {
            let effective_core = if rehearsal(core_version) {
                base_version(core_version)
            } else {
                core_version
            };
            if needs_newer(effective_core, &required) {
                return Err(format!(
                    "头 {id} 的 {} 要求最低核心版本 {required}，当前核心版本是 {core_version}",
                    place.file
                ));
            }
            if rehearsal(core_version) && needs_newer(core_version, &required) {
                let updated = rehearsed_floor(&text, place, core_version).ok_or_else(|| {
                    format!("{} 的 [{}] 里没有 miyu", path.display(), place.section)
                })?;
                std::fs::write(&path, updated)
                    .map_err(|error| format!("写不进 {}：{error}", path.display()))?;
            }
        }
    }
    Ok(())
}

/// 演练号时仅把包清单（`package.toml`）中 `[section]` 段的最低核心版本 `miyu` 临时放宽为 `core_version`，
/// 不改写组件自身的 `version`（施工 IR-0，延续 RD-20）。不是包清单或未写 `miyu` 时返回 `None`。
pub(super) fn rehearsed_floor(text: &str, place: &Place, core_version: &str) -> Option<String> {
    if !place.file.ends_with("package.toml") {
        return None;
    }
    stamped_key(text, place.section, "miyu", core_version)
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
    key_in(text, section, "version")
}

/// `text` 里 `[section]` 那一段的 `<key> = "…"` 字符串值。
fn key_in(text: &str, section: &str, key: &str) -> Option<String> {
    let prefix = format!("{key} = \"");
    let mut current = "";
    for line in text.lines() {
        if let Some(name) = header(line) {
            current = name;
        } else if current == section
            && let Some(rest) = line.trim_start().strip_prefix(&prefix)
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
