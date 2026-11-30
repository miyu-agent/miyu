//! 零件（施工 SD-2，设计 `60-系统源分包.md` 第二节、第六节第 2 条；施工 RL-8 改）：系统包（AUR、Homebrew、deb、rpm、pacman）照
//! Release 里这几份装，包管理器只管把文件放到位。终端版的压缩包照旧。
//!
//! - `miyu-core-<核心版本>-<系统>.tar.gz`（Windows 是 `.zip`，施工 RL-8 加的，安装脚本 `-Core` 用）：一层同名目录，核心的程序
//!   （`CORE`），`resources/`（只有核心自己登记的，不带头的包文件夹，免得出厂、系统加装两层各有一份），`LICENSE`，
//!   `THIRD-PARTY-LICENSES.txt`（只有核心那一段）。AUR 整层放到 `/usr/lib/miyu/`，Homebrew 放 `libexec/`；
//! - `tui-<终端版本>-<系统>.tar.gz`、`webui-<网页版本>-<系统>.tar.gz`：里面直接是包文件夹（`tui/`、`webui/`），
//!   清单照原样，程序在包文件夹的 `bin/`（系统加装那一层照它找程序），带各自的 `LICENSE`、第三方清单；包管理器原样拷到
//!   `share/miyu/packages/<编号>/`。版本照头自己清单写的。只在 Linux、macOS 上打：Windows 没有系统源（不做 scoop，评审 11-05 定）。
//!
//! 托盘的零件包在 `applet.rs`。

use std::path::{Path, PathBuf};

use toml_edit::DocumentMut;

use super::layout::{copy, copy_tree, executable, make_dir, remove, write};
use super::{Built, read, say};

/// 这一种系统出不出终端、网页的零件：Windows 不出。核心那一份四种系统都出。
pub(super) fn wanted(target: &str) -> bool {
    !target.starts_with("windows")
}

/// 核心那一份的压缩包名、里面那一层目录的名字（同名，去掉后缀）。
pub(super) fn core_name(version: &str, target: &str) -> String {
    format!("miyu-core-{version}-{target}")
}

/// 核心那一份的压缩包名：Windows 是 `.zip`，别的是 `.tar.gz`。
pub(super) fn core_archive(version: &str, target: &str) -> String {
    format!("{}.{}", core_name(version, target), super::suffix(target))
}

/// 一个头那一份的压缩包名（不带后缀）：`<编号>-<版本>-<系统>`。
pub(super) fn head_name(id: &str, version: &str, target: &str) -> String {
    format!("{id}-{version}-{target}")
}

/// 清单 `[package] version`。
pub(super) fn version_of(manifest: &str) -> Result<String, String> {
    let doc: DocumentMut = manifest
        .parse()
        .map_err(|error| format!("package.toml 不是 TOML（{error}）"))?;
    doc.get("package")
        .and_then(|item| item.get("version"))
        .and_then(|item| item.as_str())
        .map(str::to_string)
        .ok_or_else(|| "package.toml 的 [package] 里没有 version".to_string())
}

/// 搭核心那一份：`programs` 是核心的程序（完整路径，`CORE`），`resources` 下 `files`（相对它）照拷，`license`、`notices` 原样。`dir` 不能已经有。
pub(super) fn stage_core(
    programs: &[PathBuf],
    (resources, files): (&Path, &[PathBuf]),
    license: &Path,
    notices: &str,
    dir: &Path,
) -> Result<(), String> {
    if dir.exists() {
        return Err(format!("{} 已经有了", dir.display()));
    }
    make_dir(dir)?;
    for program in programs {
        let name = program
            .file_name()
            .ok_or_else(|| format!("{} 不是文件", program.display()))?;
        let to = dir.join(name);
        copy(program, &to)?;
        executable(&to)?;
    }
    for file in files {
        copy(&resources.join(file), &dir.join("resources").join(file))?;
    }
    copy(license, &dir.join("LICENSE"))?;
    write(&dir.join("THIRD-PARTY-LICENSES.txt"), notices)
}

/// 搭终端那一份的包文件夹 `dir`（名字就是编号）：`files` 是源文件和在包文件夹里的位置（清单、许可证），`program` 放进
/// `bin/`、带执行位。`dir` 不能已经有。
pub(super) fn stage_head(
    files: &[(PathBuf, PathBuf)],
    program: &Path,
    dir: &Path,
) -> Result<(), String> {
    if dir.exists() {
        return Err(format!("{} 已经有了", dir.display()));
    }
    make_dir(dir)?;
    for (from, inside) in files {
        copy(from, &dir.join(inside))?;
    }
    let name = program
        .file_name()
        .ok_or_else(|| format!("{} 不是文件", program.display()))?;
    let to = dir.join(miyu_store::packages::BIN).join(name);
    copy(program, &to)?;
    executable(&to)
}

/// 搭好零件的目录，交回（目录、压缩包里那一层的名字、压缩包）：核心那一份四种系统都有，终端、网页的 Windows 不出，托盘的只
/// Linux 出。
pub(super) fn parts(built: &Built) -> Result<Vec<(PathBuf, String, PathBuf)>, String> {
    let work = &built.work;
    let mut out = Vec::new();
    let core = core_name(&built.version, &built.target);
    let core_dir = work.join(&core);
    say(&format!("搭 {}", core_dir.display()));
    remove(&core_dir)?;
    stage_core(
        &built.core_programs,
        (&built.resources, &built.resource_files),
        &built.root.join("LICENSE"),
        &built.core_notices,
        &core_dir,
    )?;
    let core_archive = work.join(core_archive(&built.version, &built.target));
    out.push((core_dir, core, core_archive));

    if wanted(&built.target) {
        let tui_version = version_of(&read(&built.heads.tui.join("tui/package.toml"))?)?;
        let web_version = version_of(&read(&built.web.stage.join("package.toml"))?)?;
        for (id, head_version) in [("tui", &tui_version), ("webui", &web_version)] {
            // 包文件夹叫编号，放在一个单独的目录下面：压缩包里那一层就是它。
            let holder = work.join("split").join(id);
            remove(&holder)?;
            let folder = holder.join(id);
            say(&format!("搭 {}", folder.display()));
            match id {
                "tui" => stage_head(&built.tui_package, &built.tui_program, &folder)?,
                _ => copy_tree(&built.web.stage, &folder, &[])?,
            }
            let name = head_name(id, head_version, &built.target);
            out.push((folder, id.to_string(), work.join(format!("{name}.tar.gz"))));
        }
    } else {
        say("这台不出终端、网页的零件（没有系统源）");
    }
    if super::applet::part_wanted(&built.target) {
        let name = super::applet::part_name(&built.version, &built.target);
        let folder = work.join(&name);
        say(&format!("搭 {}", folder.display()));
        remove(&folder)?;
        super::applet::stage_part(&built.heads.applet, &built.applet_program, &folder)?;
        out.push((folder, name.clone(), work.join(format!("{name}.tar.gz"))));
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
