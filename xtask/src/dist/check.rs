//! `cargo xtask dist-check <压缩包或者桌面版暂存目录>`（施工 RL-2，设计 `59-发版.md` 第四节第 4 条、`12-进程形态与分发.md`
//! 第八节 R14）：发布前查包。解开 `cargo xtask dist` 打的终端版压缩包，一样一样对：
//!
//! 1. 名字是 `miyu-<工作区版本>-<本机>.tar.gz`（Windows `.zip`），里面只有一层同名目录；
//! 2. 核心的程序（`CORE`，Unix 上四个、Windows 上三个）和终端的程序都在，网页的不该在（施工 RL-8）；Unix 上能跑，Windows 上
//!    不要 VC++ 运行库（施工 CRT-1，`crt.rs`），macOS 上是链式修正、最低系统 12.0（施工 MO-6，`macho.rs`）；`LICENSE` 和仓库的
//!    一字不差；`THIRD-PARTY-LICENSES.txt` 里有核心那一份；`README.txt` 写的是这一版、这一种；
//! 3. `resources/` 照仓库登记的清单逐项比字节（旧版漏过资源文件），多出来的也报；终端的包文件夹齐（清单和许可证），网页的不该有；
//! 4. 跑包里的 `miyu --version`，报的是这一版；隔离的临时数据根里跑 `miyu check`，要过（不设 `MIYU_RESOURCES`，照旁边的 `resources/`
//!    找），跑完 `miyu core stop`。
//!
//! 零件（核心、终端、网页的，`parts.rs`；托盘的，`desktop.rs`）和桌面版暂存目录（`desktop.rs`）照各自的样子查。
//!
//! 有一样不对就退出码 1，这一趟不发。解开的目录查完删掉：先等里面的程序都退了（Windows 上跑着的删不掉，施工 SD-2补，`settle.rs`）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use super::archive::{slashed, walk};
use super::fetch::tracked;
use super::layout::make_dir;
use super::{APPLET_PROGRAM, CORE, HOST, TUI_PROGRAM, WEB_PROGRAM, archive_name, read, version};

/// 终端版里的程序：核心的，加上终端。
pub(super) fn terminal_programs() -> Vec<&'static str> {
    CORE.iter().copied().chain([TUI_PROGRAM]).collect()
}

/// 桌面版里的程序：核心的，加上网页、托盘；macOS、Windows 的另带终端（主人 2026-11-30 晚定，`applet::desktop_has_tui`）。
pub(super) fn desktop_programs(target: &str) -> Vec<&'static str> {
    let mut programs: Vec<&'static str> = CORE.to_vec();
    if super::applet::desktop_has_tui(target) {
        programs.push(TUI_PROGRAM);
    }
    programs.extend([WEB_PROGRAM, APPLET_PROGRAM]);
    programs
}

/// `cargo xtask dist-check <压缩包或者桌面版暂存目录>`。
pub fn run(root: &Path, args: &[String]) -> ExitCode {
    let [archive] = args else {
        eprintln!("用法：cargo xtask dist-check <压缩包或者桌面版暂存目录>");
        return ExitCode::from(2);
    };
    match check(root, Path::new(archive)) {
        Ok(problems) if problems.is_empty() => {
            println!("查包：没有问题");
            ExitCode::SUCCESS
        }
        Ok(problems) => {
            problems
                .iter()
                .for_each(|problem| println!("  ✗ {problem}"));
            println!("查包：{} 处不对，这一趟不发", problems.len());
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("查包：{error}");
            ExitCode::FAILURE
        }
    }
}

fn check(root: &Path, archive: &Path) -> Result<Vec<String>, String> {
    // 查包的家目录就在压缩包旁边，核心只认绝对路径的 MIYU_HOME。
    let archive = &std::path::absolute(archive)
        .map_err(|error| format!("{} 换不成绝对路径：{error}", archive.display()))?;
    let version = version(&read(&root.join("Cargo.toml"))?)?;
    let target = HOST.ok_or("本机不是发的四种系统之一，跑不了包里的程序")?;
    let name = archive
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // 桌面版暂存目录（施工 RL-8）：不是压缩包，直接查。
    if archive.is_dir() {
        return desktop::stage(root, archive, &version, target);
    }
    let expected = archive_name(&version, target);
    // 零件（施工 SD-2、RL-8）：核心那一份（四种系统都有）、终端和网页的（Windows 没有）、托盘的（只 Linux 有）。
    let core = super::split::core_archive(&version, target);
    if name == core {
        return checked_core(root, archive, &version, target);
    }
    if super::split::wanted(target)
        && let Some((id, head_version)) = parts::head_of(&name, target)
    {
        return checked_head(archive, &archive.with_file_name(&core), id, &head_version);
    }
    let applet = format!("{}.tar.gz", super::applet::part_name(&version, target));
    if super::applet::part_wanted(target) && name == applet {
        return desktop::applet_part(archive, &version, target);
    }
    if name != expected {
        return Ok(vec![format!(
            "压缩包叫 {name}，这一版、这一种该叫 {expected}（或者零件 {core}、tui-<版本>-{target}.tar.gz、\
             webui-<版本>-{target}.tar.gz、{applet}）"
        )]);
    }
    let stem = format!("miyu-{version}-{target}");
    let work = archive.with_file_name(format!("{stem}.check"));
    settle::remove_settled(&work)?;
    make_dir(&work)?;
    let found = unpack(archive, &work).and_then(|()| {
        let mut problems = top(&work, &stem)?;
        if problems.is_empty() {
            let dir = work.join(&stem);
            let resources = tracked(root, "resources")?;
            problems.extend(contents(root, &dir, &version, target, &resources)?);
            problems.extend(runs(&dir, &work.join("home"), &version));
        }
        Ok(problems)
    });
    settle::remove_settled(&work)?;
    found
}

/// 核心那一份（施工 SD-2；Windows 的 `.zip` 施工 RL-8 加的）：一层 `miyu-core-<版本>-<系统>/`，照仓库比，再跑包里的 `miyu --version`、隔离的数据根里 `miyu check`。
fn checked_core(
    root: &Path,
    archive: &Path,
    version: &str,
    target: &str,
) -> Result<Vec<String>, String> {
    let stem = super::split::core_name(version, target);
    let work = archive.with_file_name(format!("{stem}.check"));
    settle::remove_settled(&work)?;
    make_dir(&work)?;
    let found = unpack(archive, &work).and_then(|()| {
        let mut problems = top(&work, &stem)?;
        if problems.is_empty() {
            let dir = work.join(&stem);
            let resources = tracked(root, "resources")?;
            problems.extend(parts::core_contents(root, &dir, target, &resources)?);
            problems.extend(runs(&dir, &work.join("home"), version));
        }
        Ok(problems)
    });
    settle::remove_settled(&work)?;
    found
}

/// 头那一份（施工 SD-2）：一层包文件夹 `<编号>/`，看齐不齐；再照系统加装层的找法放好，问旁边核心那一份 `core` 认不认得出。
fn checked_head(
    archive: &Path,
    core: &Path,
    id: &str,
    version: &str,
) -> Result<Vec<String>, String> {
    let work = archive.with_file_name(format!("{id}.check"));
    settle::remove_settled(&work)?;
    make_dir(&work)?;
    let distro = work.join("distro");
    let found = unpack(archive, &distro).and_then(|()| {
        let mut problems = top(&distro, id)?;
        if problems.is_empty() {
            problems.extend(parts::head_contents(&distro.join(id), id, version));
            problems.extend(parts::as_distro(core, &work, &distro, id)?);
        }
        Ok(problems)
    });
    settle::remove_settled(&work)?;
    found
}

/// 解开 `archive` 到 `into`：`.zip` 照 zip，别的照 tar.gz。两种都不许写到目录外面（`..`、绝对路径）。
pub(crate) fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    let file =
        fs::File::open(archive).map_err(|error| format!("{}：{error}", archive.display()))?;
    let failed = |error: &dyn std::fmt::Display| format!("{} 解不开：{error}", archive.display());
    if archive.extension().is_some_and(|ext| ext == "zip") {
        zip::ZipArchive::new(file)
            .and_then(|mut zip| zip.extract(into))
            .map_err(|error| failed(&error))
    } else {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
        tar.set_preserve_permissions(true);
        tar.unpack(into).map_err(|error| failed(&error))
    }
}

/// 解出来的只有一层 `stem/`。
fn top(work: &Path, stem: &str) -> Result<Vec<String>, String> {
    let names: Vec<String> = fs::read_dir(work)
        .map_err(|error| format!("{}：{error}", work.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    Ok(match names.as_slice() {
        [one] if one == stem && work.join(one).is_dir() => Vec::new(),
        _ => vec![format!("里面该只有一层 {stem}/，解出来的是 {names:?}")],
    })
}

/// 照仓库比包里的东西。`resources` 是仓库里登记了的资源文件（相对仓库根，`resources/…`）。
pub(super) fn contents(
    root: &Path,
    dir: &Path,
    version: &str,
    target: &str,
    resources: &[PathBuf],
) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    let exe = if target.starts_with("windows") {
        ".exe"
    } else {
        ""
    };
    problems.extend(programs(dir, &terminal_programs(), target));
    for program in [WEB_PROGRAM, APPLET_PROGRAM] {
        if dir.join(format!("{program}{exe}")).exists() {
            problems.push(format!("终端版不该带 {program}{exe}：它在桌面版里"));
        }
    }
    if fs::read(dir.join("LICENSE")).ok() != fs::read(root.join("LICENSE")).ok() {
        problems.push("LICENSE 和仓库的不一样，或者没有".to_string());
    }
    let core_notices = read(&root.join("THIRD-PARTY-LICENSES.txt"))?;
    let notices = fs::read_to_string(dir.join("THIRD-PARTY-LICENSES.txt")).unwrap_or_default();
    if !notices.contains(core_notices.trim_end()) {
        problems.push("THIRD-PARTY-LICENSES.txt 里没有核心那一份（或者没有这个文件）".to_string());
    }
    let readme = fs::read_to_string(dir.join("README.txt")).unwrap_or_default();
    if !readme.starts_with(&format!("Miyu {version} ({target})\n")) {
        problems.push(format!("README.txt 开头该写 Miyu {version} ({target})"));
    }

    let shipped = dir.join("resources");
    problems.extend(resources_match(
        root,
        &shipped,
        resources,
        &["packages/tui/"],
    )?);
    let needed = [
        "packages/tui/package.toml",
        "packages/tui/LICENSE",
        "packages/tui/THIRD-PARTY-LICENSES.txt",
    ];
    for file in needed {
        if !shipped.join(file).is_file() {
            problems.push(format!("少了 resources/{file}"));
        }
    }
    Ok(problems)
}

/// 包里的 `shipped`（`resources/`）照仓库登记的 `resources`（相对仓库根，`resources/…`）逐项比字节，多出来的也报；`heads` 里哪一个
/// 开头的是头的包文件夹（`packages/tui/` 这样），不算多出来的。
pub(super) fn resources_match(
    root: &Path,
    shipped: &Path,
    resources: &[PathBuf],
    heads: &[&str],
) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    // 比、报都用 `resources/` 下的相对路径、一律 `/`（[`relative`]）：`git ls-files` 写的是 `/`，包里走出来的照系统的分隔符，
    // Windows 上是 `\`。
    let listed: std::collections::BTreeSet<String> =
        resources.iter().map(|file| relative(file)).collect();
    for inside in &listed {
        let from_repo = root.join("resources").join(inside);
        match fs::read(shipped.join(inside)) {
            Err(_) => problems.push(format!("少了资源 resources/{inside}")),
            Ok(bytes) if fs::read(&from_repo).ok().as_deref() != Some(bytes.as_slice()) => {
                problems.push(format!("资源 resources/{inside} 和仓库的不一样"));
            }
            Ok(_) => {}
        }
    }
    let mut entries = Vec::new();
    if shipped.is_dir() {
        walk(shipped, Path::new(""), &mut entries)?;
    }
    for (inside, source) in &entries {
        let inside = relative(inside);
        if source.is_some()
            && !listed.contains(&inside)
            && !heads.iter().any(|head| inside.starts_with(head))
        {
            problems.push(format!("resources/{inside} 不在仓库的清单里"));
        }
    }
    Ok(problems)
}

/// 目录 `dir` 里的程序 `names` 都在、能跑；Windows 上不要 VC++ 运行库（施工 CRT-1），macOS 上是链式修正、最低系统 12.0
/// （施工 MO-6）。交回问题。
pub(super) fn programs(dir: &Path, names: &[&str], target: &str) -> Vec<String> {
    let exe = if target.starts_with("windows") {
        ".exe"
    } else {
        ""
    };
    let mut problems = Vec::new();
    for program in names {
        let file = dir.join(format!("{program}{exe}"));
        if !file.is_file() {
            problems.push(format!("少了程序 {program}{exe}"));
        } else if !runnable(&file) {
            problems.push(format!("{program}{exe} 不能跑（没有执行位）"));
        } else if target.starts_with("windows") {
            problems.extend(crt::problem(&file, &format!("{program}{exe}")));
        } else if target.starts_with("macos") {
            problems.extend(macho::problem(&file, program));
        }
    }
    problems
}

/// 目录 `dir` 里 macOS 的程序 `names` 有哪些不是链式修正、最低系统 12.0（施工 MO-6，`macho.rs`）。`dist` 打压缩包、搭好桌面版
/// 暂存目录以前用它；查包时 [`programs`] 逐个查。
pub(super) fn chained(dir: &Path, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter_map(|program| macho::problem(&dir.join(program), program))
        .collect()
}

/// `resources/` 下的相对路径，写成 `/` 分开的字：去掉开头的 `resources`，系统的分隔符和 Windows 写法的 `\\` 都换成 `/`。
pub(super) fn relative(path: &Path) -> String {
    let text = slashed(path).replace('\\', "/");
    match text.strip_prefix("resources/") {
        Some(inside) => inside.to_string(),
        None => text,
    }
}

/// 跑包里的 `miyu`：`--version` 报这一版；隔离的数据根 `home` 里 `miyu check` 要过，跑完叫核心停下。
fn runs(dir: &Path, home: &Path, version: &str) -> Vec<String> {
    let miyu = dir.join(format!("miyu{}", std::env::consts::EXE_SUFFIX));
    let mut problems = Vec::new();
    match isolated(&miyu, home).arg("--version").output() {
        Ok(done) if done.status.success() => {
            let said = String::from_utf8_lossy(&done.stdout).trim().to_string();
            if said != format!("miyu {version}") {
                problems.push(format!(
                    "miyu --version 报的是「{said}」，该是 miyu {version}"
                ));
            }
        }
        Ok(done) => problems.push(format!("miyu --version 没成功（{}）", done.status)),
        Err(error) => problems.push(format!("miyu 起不来（{error}）")),
    }
    match isolated(&miyu, home).arg("check").output() {
        Ok(done) if done.status.success() => {}
        Ok(done) => problems.push(format!(
            "miyu check 没过（{}）：{}{}",
            done.status,
            String::from_utf8_lossy(&done.stdout).trim(),
            String::from_utf8_lossy(&done.stderr).trim()
        )),
        Err(error) => problems.push(format!("miyu check 起不来（{error}）")),
    }
    if let Err(error) = isolated(&miyu, home).args(["core", "stop"]).status() {
        problems.push(format!("miyu core stop 起不来（{error}）"));
    }
    problems
}

/// 包里的 `miyu`，数据根指到 `home`，别的 `MIYU_` 开头的环境变量都去掉（尤其 `MIYU_RESOURCES`：要照旁边的 `resources/` 找）。
fn isolated(miyu: &Path, home: &Path) -> Command {
    let mut command = Command::new(miyu);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("MIYU_") {
            command.env_remove(&name);
        }
    }
    command.env("MIYU_HOME", home);
    command
}

/// 能跑：Unix 上有执行位；Windows 上在就算。
fn runnable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(file).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        file.is_file()
    }
}

mod crt;
pub(super) mod desktop;
mod macho;
mod parts;
mod settle;

#[cfg(test)]
mod tests;
