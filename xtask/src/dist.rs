//! `cargo xtask dist`（施工 RL-1，设计 `59-发版.md` 第三节第 1 条、第六节第 1 条；施工 RL-8 改成三种体验）：本机打本机那一种。
//!
//! 1. 版本照 `Cargo.toml` 的 `[workspace.package] version`；系统照本机（`linux-x86_64`、`linux-aarch64`、`macos-aarch64`、
//!    `windows-x86_64`），写了 `--target` 的要和本机一样，不交叉编。
//! 2. 照 `heads.toml` 把三个头（终端、网页、托盘）取进 `<dist>/heads/<编号>/`，对版本（`heads_build.rs`）。
//! 3. 编，都是 release、`--locked`：核心的 `miyu`、`miyu-sandbox`、`miyu-extract`、`miyu-watchdog`（只在 Unix 上，[`CORE`]）；
//!    终端的 `miyu-tui`；网页的 `miyu-web`；托盘的 `miyu-applet`（`applet.rs`）。头在各自的检出里照各自的工具链编：外面这个
//!    cargo 给的 `RUSTUP_TOOLCHAIN`、`CARGO_TARGET_DIR` 这些不带过去。本机是 `linux-x86_64` 的，核心照排函数的流程编（施工
//!    LW-1，`order.rs`）；要 QEMU 的用户态模拟器，取头之前先找。终端界面钉的提交认排函数的，编它时带上一份空清单。本机是
//!    `macos-aarch64` 的，核心的三个程序、终端界面多带一个链接器垫片，照仓库里的起点清单排 `miyu`、`miyu-tui`（施工 MO-3，
//!    `order/macos.rs`）。带 `--no-order` 的照原来的办法编，不排。macOS 上编要发出去的程序（核心、终端、网页、托盘）cargo 的
//!    环境里都带最低系统 12.0（施工 MO-6，[`MACOS_MINIMUM`]），打包以前核对。
//! 4. 终端版 `miyu-<版本>-<系统>/`：核心的程序（[`CORE`]）和终端（`miyu-tui`）放一起；`resources/` 是仓库里登记了的资源，加上
//!    终端的包文件夹 `packages/tui/`；`LICENSE`；`THIRD-PARTY-LICENSES.txt` 合核心、终端两份；`README.txt`。网页不进终端版
//!    （施工 RL-8：要网页的装桌面版，或者 `miyu pkg install webui`）。
//!
//!    排函数的（施工 LW-6，`order.rs` 的 `staged`）：搭好以后对着这个目录再录一遍，核心照新清单重链，终端界面带着它的清单再编，
//!    两个程序重新拷进目录、各自核对。macOS 上只对目录里的 `miyu`、`miyu-tui` 照垫片写出的符号清单各核对一次。
//! 5. 打成 `miyu-<版本>-<系统>.tar.gz`（Windows 是 `.zip`），里面一层同名目录，照名字排、不带属主和时刻；印路径、SHA-256、大小。
//! 6. 零件（`split.rs`、`applet.rs`）：只有核心的 `miyu-core-<版本>-<系统>`（四种系统都出，Windows 是 `.zip`）；终端、网页的
//!    包文件夹 `tui-…`、`webui-…`（Windows 不出）；托盘的 `miyu-applet-<版本>-linux-<架构>.tar.gz`（只 Linux 出）。
//! 7. 桌面版暂存目录 `<dist>/stage/desktop-<系统>/`（`applet.rs`，不打压缩包、不发布）：给打 msi、dmg、Linux 完整包的任务用。
//!
//! `<dist>` 默认是 cargo 的 target 目录下的 `dist/`，`--out` 换地方。查包是 `cargo xtask dist-check`（`check.rs`）。

mod applet;
mod archive;
pub mod check;
mod fetch;
mod heads_build;
mod layout;
mod reuse;
mod split;
mod stamp;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use toml_edit::DocumentMut;

use crate::{heads, order};
use archive::{digest, pack};
use fetch::tracked;
pub(crate) use fetch::{head_cargo, output, status, target_dir};
use layout::{Sources, notices, readme, remove, replace, stage};
#[cfg(test)]
use {crate::heads::Pin, layout::executable};

/// 本机是哪一种系统，发的四种以外的是 `None`。
pub const HOST: Option<&str> = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("linux-x86_64")
} else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
    Some("linux-aarch64")
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some("macos-aarch64")
} else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    Some("windows-x86_64")
} else {
    None
};

/// macOS 的发行包照这个最低系统编（施工 MO-6，设计 `12-进程形态与分发.md` 第六节的平台表）：编要发出去的程序时 cargo 的
/// 环境里带 `MACOSX_DEPLOYMENT_TARGET=12.0`（[`released`]），rustc 照它链接，`cc` 编的 C 依赖（SQLite、zstd、ring）也照它编。
///
/// 为什么是 12：rustc 在 `aarch64-apple-darwin` 上默认照 11.0，苹果的链接器照 11.0 写老式的修正信息（`LC_DYLD_INFO_ONLY`），
/// 启动时 dyld 把程序里带指针的只读数据（`__DATA_CONST`）整段改写一遍，这些页成了脏页、一直算进占用（rc.5 的核心 1024 kB、
/// 终端界面 592 kB）。照 12.0 链接器就改用链式修正（`LC_DYLD_CHAINED_FIXUPS`），macOS 13 起内核读到哪一页才修正哪一页，
/// 修正过的页是干净的、不算进占用。macOS 12 上程序照样能跑，只是不省；写 13.0 只会多排除 macOS 12 的人，没有多的好处。
/// 只管发行包：平时开发的 `cargo build`、测试不设（2026-11-28 项目主人定可以提）。打包前（`check::chained`）、查包时都核对。
pub(crate) const MACOS_MINIMUM: &str = "12.0";

/// 告诉 rustc 和 `cc` 最低系统的环境变量。
const DEPLOYMENT: &str = "MACOSX_DEPLOYMENT_TARGET";

/// 给编要发出去的程序的 cargo 命令 `command` 照打的那一种系统 `target` 补环境：macOS 上带最低系统（[`MACOS_MINIMUM`]），
/// 别的系统原样交回。核心、终端界面、网页、托盘的编译和同一个 target 目录里的量尺都经它：漏了一处，那个程序就还是 11.0
/// （打包前的自查拦下）；量尺不发出去，但和核心共用依赖，不带的话依赖要照 11.0 再编一遍。
pub(crate) fn released<'c>(command: &'c mut Command, target: &str) -> &'c mut Command {
    if target.starts_with("macos") {
        command.env(DEPLOYMENT, MACOS_MINIMUM);
    }
    command
}

/// 核心的程序，照这个先后编、放（排函数的流程也照它编，`order.rs`）：Unix 上四个，多一个看门的 `miyu-watchdog`（施工 LW-28，
/// 核心照它看着自己起的子进程）；Windows 上核心进作业对象、用不到它，三个，不编也不放。打包、查包都只打、只查本机这一种系统，
/// 所以照编 xtask 的这一种系统分。
#[cfg(unix)]
pub(crate) const CORE: &[&str] = &["miyu", "miyu-sandbox", "miyu-extract", "miyu-watchdog"];
/// 同上：Windows 上的三个。
#[cfg(not(unix))]
pub(crate) const CORE: &[&str] = &["miyu", "miyu-sandbox", "miyu-extract"];

/// 终端、网页、托盘的程序。
const TUI_PROGRAM: &str = "miyu-tui";
const WEB_PROGRAM: &str = "miyu-web";
const APPLET_PROGRAM: &str = "miyu-applet";

/// 命令行：打给哪一种、放在哪、排不排函数。
#[derive(Debug, PartialEq, Eq)]
struct Options {
    target: String,
    out: Option<PathBuf>,
    /// 没写 `--no-order` 的是 `true`；只在能排的机器上起作用（`order::WAY`）。
    order: bool,
    /// 没写 `--no-probe` 的是 `true`：macOS 上照起点清单排完、核对过以后带探针跑一轮，写出下一次的起点清单（施工 MO-4）。
    /// 别的系统上不起作用；`--no-order` 时也不跑。
    probe: bool,
    /// 复用已发布的 `.miyu` 组件包目录（施工 IR-6）：若目录里有对应平台包则直接解包校验，不再从源码重编。
    reuse_miyu: Option<PathBuf>,
}

/// 打好的一个压缩包。
#[derive(Debug)]
struct Packed {
    path: PathBuf,
    sha256: String,
    bytes: u64,
}

/// 编好、取好的东西：搭终端版以外的几份（零件、桌面版暂存目录）都从这里拿。
struct Built {
    version: String,
    target: String,
    /// `<dist>`。
    work: PathBuf,
    /// 核心的程序（完整路径，照 [`CORE`]）。
    core_programs: Vec<PathBuf>,
    tui_program: PathBuf,
    /// 终端的包文件夹：源文件、在包文件夹里的位置。
    tui_package: Vec<(PathBuf, PathBuf)>,
    /// 网页的程序、`pack-web.py --stage` 搭好的包文件夹（带 `bin/`）。
    web: heads_build::Web,
    applet_program: PathBuf,
    heads: heads_build::Checkouts,
    /// 核心仓库的 `resources/` 和里面登记了的文件（相对它）。
    resources: PathBuf,
    resource_files: Vec<PathBuf>,
    root: PathBuf,
    core_notices: String,
    /// 核心仓库 `LICENSES/` 下登记了的文件（相对仓库根）。
    core_licenses: Vec<PathBuf>,
}

/// `cargo xtask dist [--target <系统>] [--out <目录>] [--no-order]`。
pub fn run(root: &Path, cargo: &str, args: &[String]) -> ExitCode {
    match dist(root, cargo, args) {
        Ok(all) => {
            for packed in all {
                println!("打好了 {}", packed.path.display());
                println!("SHA-256：{}", packed.sha256);
                println!("大小：{} 字节", packed.bytes);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("dist：{error}");
            ExitCode::FAILURE
        }
    }
}

fn dist(root: &Path, cargo: &str, args: &[String]) -> Result<Vec<Packed>, String> {
    let options = options(args, HOST)?;
    // 缺模拟器、缺 nm 的在取头、编之前就报。
    let emulator = match options.order && order::WAY == order::Way::Emulator {
        true => Some(order::tools()?),
        false => None,
    };
    let version = version(&read(&root.join("Cargo.toml"))?)?;
    let pins = heads::pins(&read(&root.join(heads::PATH))?).map_err(|found| found.join("\n"))?;
    let target_dir = target_dir(root, cargo)?;
    // macOS 照起点清单排的（施工 MO-3）：缺 nm、cc，起点清单读不了的，也在取头、编之前报。
    let shims = match options.order && order::WAY == order::Way::Shim {
        true => Some(order::macos::prepare(root, &target_dir)?),
        false => None,
    };
    // 带探针跑一轮的（施工 MO-4）：探针也在取头、编之前编好，编不过当场报。
    let library = match (&shims, options.probe) {
        (Some(_), true) => Some(order::probe::build(root, &target_dir)?),
        _ => None,
    };
    let work = options
        .out
        .clone()
        .unwrap_or_else(|| target_dir.join("dist"));
    let exe = std::env::consts::EXE_SUFFIX;

    let heads = heads_build::fetch_all(&work, &pins, &version)?;
    let core_order = core(
        cargo,
        root,
        &options.target,
        emulator.as_deref(),
        shims.as_ref(),
    )?;
    let reused_tui = match &options.reuse_miyu {
        Some(dir) => reuse::try_tui(dir, &work, &options.target, &version)?,
        None => None,
    };
    // 终端界面认清单的，先带一份空清单编（符号名和排过的一样，量尺照它的符号表换函数名）；复用已发布 .miyu 时跳过编译与重排。
    let tui_list = match (&emulator, &reused_tui) {
        (Some(_), None) => order::tui_list(&heads.tui, &target_dir)?,
        _ => None,
    };
    let tui_order = match &reused_tui {
        Some(_) => None,
        None => heads_build::tui(
            &heads.tui,
            &options.target,
            tui_list.as_deref(),
            shims.as_ref(),
        )?,
    };
    let web = match &options.reuse_miyu {
        Some(dir) => match reuse::try_web(dir, &work, &options.target, &version)? {
            Some(reused) => reused,
            None => heads_build::web(&heads.web, &work, &options.target)?,
        },
        None => heads_build::web(&heads.web, &work, &options.target)?,
    };
    let applet_program = applet::build(&heads.applet, &options.target)?;

    let release = target_dir.join("release");
    let core_programs: Vec<PathBuf> = CORE
        .iter()
        .map(|name| release.join(format!("{name}{exe}")))
        .collect();
    let (tui_program, tui_package, tui_notices) = match reused_tui {
        Some(reused) => (reused.binary, reused.package_files, reused.notices),
        None => (
            heads
                .tui
                .join("target/release")
                .join(format!("{TUI_PROGRAM}{exe}")),
            heads_build::tui_package(&heads.tui)?,
            read(&heads.tui.join("THIRD-PARTY-LICENSES.txt"))?,
        ),
    };
    let built = Built {
        tui_package,
        resource_files: tracked(root, "resources")?
            .into_iter()
            .map(|file| {
                file.strip_prefix("resources")
                    .unwrap_or(&file)
                    .to_path_buf()
            })
            .collect(),
        resources: root.join("resources"),
        core_notices: read(&root.join("THIRD-PARTY-LICENSES.txt"))?,
        core_licenses: tracked(root, "LICENSES")?,
        root: root.to_path_buf(),
        version,
        target: options.target.clone(),
        work: work.clone(),
        core_programs,
        tui_program,
        web,
        applet_program,
        heads,
    };
    let mut programs = built.core_programs.clone();
    programs.push(built.tui_program.clone());
    let sources = Sources {
        programs,
        resources: built.resources.clone(),
        resource_files: built.resource_files.clone(),
        tui_package: built.tui_package.clone(),
        license: root.join("LICENSE"),
        notices: notices(&built.core_notices, &[(&pins[0], &tui_notices)]),
        readme: readme(&built.version, &options.target),
    };
    let name = format!("miyu-{}-{}", built.version, options.target);
    let dir = work.join(&name);
    say(&format!("搭 {}", dir.display()));
    remove(&dir)?;
    stage(&sources, &dir)?;
    if let Some(emulator) = &emulator {
        let staged = order::Staged {
            dir: &dir,
            tui: &built.heads.tui,
            tui_list: tui_list.as_deref(),
        };
        order::staged(cargo, root, emulator, &staged, &say)?;
        let mut again = vec![(
            built.core_programs[0].clone(),
            order::core_list(&target_dir),
        )];
        if let Some(list) = tui_list {
            again.push((built.tui_program.clone(), list));
        }
        for (program, list) in &again {
            say(&format!(
                "排函数：把 {} 重新拷进发行包目录、核对",
                program.display()
            ));
            let shipped = replace(program, &dir)?;
            let placed = order::check(&shipped, list)
                .map_err(|error| format!("核对 {}：{error}", shipped.display()))?;
            say(&format!("排函数：{placed}"));
        }
    }
    if let (Some(core_order), Some(tui_order)) = (&core_order, &tui_order) {
        for (program, list) in [(CORE[0], core_order), (TUI_PROGRAM, tui_order)] {
            let shipped = dir.join(format!("{program}{exe}"));
            say(&format!("排函数：核对 {}", shipped.display()));
            let placed = order::check(&shipped, list)
                .map_err(|error| format!("核对 {}：{error}", shipped.display()))?;
            say(&format!("排函数：{placed}"));
        }
    }
    if let (Some(shims), Some(library)) = (&shims, &library) {
        let round = order::probe::Round {
            root,
            cargo,
            target: &target_dir,
            dir: &dir,
            out: &work.join("order"),
            library,
            shims,
        };
        order::probe::round(&round, &say)?;
    }
    let unprobed = |dir: &Path| match &library {
        Some(library) => order::probe::clean(dir, library),
        None => Ok(()),
    };
    // macOS 的程序都要是链式修正、最低系统 12.0（施工 MO-6）：哪一处编译漏带了环境变量，在这里拦下、不打包。零件、桌面版
    // 用的是同一批核心、终端的程序；网页、托盘的在桌面版暂存目录搭好以后另查（`applet::desktop`）。
    macos_chained(&options.target, &dir, &check::terminal_programs())?;
    let archive = work.join(archive_name(&built.version, &options.target));
    say("打压缩包");
    pack(&dir, &name, &archive)?;
    let mut all = vec![packed(archive)?];
    for (folder, top, archive) in split::parts(&built)? {
        unprobed(&folder)?;
        pack(&folder, &top, &archive)?;
        all.push(packed(archive)?);
    }
    let desktop = applet::desktop(&built)?;
    unprobed(&desktop)?;
    say(&format!("桌面版暂存目录搭好了：{}", desktop.display()));
    Ok(all)
}

/// 编核心：排函数的照 `order.rs` 的流程编（交回 `None`，清单在 target 目录里）；macOS 带垫片的交回这一次的符号清单；别的照
/// 原来的命令编。
fn core(
    cargo: &str,
    root: &Path,
    target: &str,
    emulator: Option<&Path>,
    shims: Option<&order::macos::Shims>,
) -> Result<Option<PathBuf>, String> {
    if let Some(emulator) = emulator {
        say("编核心（排函数）");
        order::run(cargo, root, emulator, true, &say)?;
        return Ok(None);
    }
    say("编核心");
    let mut core = Command::new(cargo);
    released(&mut core, target)
        .current_dir(root)
        .args(["build", "--release", "--locked"])
        .args(CORE.iter().flat_map(|name| ["-p", name]));
    // 带垫片编过以后，不能再对 `-p miyu` 跑不带垫片的 cargo build：它会重编、盖掉排过的那一份（`order/macos.rs`）。
    match shims {
        Some(shims) => Ok(Some(shims.core.build(&mut core, &say)?)),
        None => status(&mut core).map(|()| None),
    }
}

/// macOS 上目录 `dir` 里的程序 `programs` 都要是链式修正、最低系统 12.0（施工 MO-6）；别的系统不查。
fn macos_chained(target: &str, dir: &Path, programs: &[&str]) -> Result<(), String> {
    if !target.starts_with("macos") {
        return Ok(());
    }
    say(&format!(
        "核对 {} 里 macOS 的程序是链式修正、最低系统 12.0",
        dir.display()
    ));
    let found = check::chained(dir, programs);
    if found.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} 里有程序不是照最低系统 {MACOS_MINIMUM} 编的，不打包：\n  {}",
        dir.display(),
        found.join("\n  ")
    ))
}

/// 打好的一个压缩包：算 SHA-256、字节数。
fn packed(path: PathBuf) -> Result<Packed, String> {
    let (sha256, bytes) = digest(&path)?;
    Ok(Packed {
        path,
        sha256,
        bytes,
    })
}

/// 读命令行。不写 `--target` 的照本机；写了的要和本机一样（不交叉编）。
fn options(args: &[String], host: Option<&str>) -> Result<Options, String> {
    let Some(host) = host else {
        return Err("本机不是发的四种系统之一（linux-x86_64、linux-aarch64、macos-aarch64、windows-x86_64）".to_string());
    };
    let mut target = None;
    let mut out = None;
    let mut order = true;
    let mut probe = true;
    let mut reuse_miyu = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--target" => target = Some(rest.next().ok_or("--target 后面要写系统")?.clone()),
            "--out" => out = Some(PathBuf::from(rest.next().ok_or("--out 后面要写目录")?)),
            "--reuse-miyu" => {
                reuse_miyu = Some(PathBuf::from(
                    rest.next().ok_or("--reuse-miyu 后面要写目录")?,
                ))
            }
            order::NO_ORDER => order = false,
            order::NO_PROBE => probe = false,
            other => {
                return Err(format!(
                    "不认识的参数 {other}；用法：cargo xtask dist [--target <系统>] [--out <目录>] [--no-order] \
                     [--no-probe] [--reuse-miyu <目录>]"
                ));
            }
        }
    }
    let target = target.unwrap_or_else(|| host.to_string());
    if target != host {
        return Err(format!(
            "只打本机那一种（{host}），写的是 {target}：别的系统在那种系统上打"
        ));
    }
    Ok(Options {
        target,
        out,
        order,
        probe,
        reuse_miyu,
    })
}

/// `Cargo.toml` 的 `[workspace.package] version`。
fn version(manifest: &str) -> Result<String, String> {
    let doc: DocumentMut = manifest
        .parse()
        .map_err(|error| format!("Cargo.toml 不是 TOML（{error}）"))?;
    doc.get("workspace")
        .and_then(|item| item.get("package"))
        .and_then(|item| item.get("version"))
        .and_then(|item| item.as_str())
        .map(str::to_string)
        .ok_or_else(|| "Cargo.toml 的 [workspace.package] 里没有 version".to_string())
}

/// 压缩包的名字：`miyu-<版本>-<系统>.tar.gz`，Windows 的是 `.zip`。
fn archive_name(version: &str, target: &str) -> String {
    format!("miyu-{version}-{target}.{}", suffix(target))
}

/// 压缩包的后缀：Windows 是 `zip`，别的是 `tar.gz`。
fn suffix(target: &str) -> &'static str {
    if target.starts_with("windows") {
        "zip"
    } else {
        "tar.gz"
    }
}

fn say(what: &str) {
    println!("== {what}");
}

fn read(file: &Path) -> Result<String, String> {
    fs::read_to_string(file).map_err(|error| format!("{}：{error}", file.display()))
}

#[cfg(test)]
mod tests;
