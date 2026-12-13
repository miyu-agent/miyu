//! 发行版里的 deb、rpm、pacman 包怎么升（施工 UP-6，打包施工单 v2 第三节「Linux 的 deb、rpm、pacman」）：查装了哪几个 Miyu 的
//! 包，下载同名的新版、照清单对 SHA-256，放进别人也能读的临时目录，交给包管理器一起装。终端版、桌面版同一个版本，一起装正好满足
//! 两边写死版本的依赖（施工单 v2 第四节「版本必须完全一样」）。
//!
//! 提权：已经是 root 的直接调包管理器（容器里测就走这条）；有 `pkexec` 的经它调，图形界面里弹认证框，终端里它自己注册一个文字的
//! 认证代理；都没有的不自己 `sudo`，说出整条 `sudo …` 让人敲，下载的包留着。`pkexec` 退出码 126 是人取消了，127 是没授权或者出错。
//!
//! 装完不停核心、不停网页服务（2026-11-30 项目主人定 D-2）：提示一句怎么重启。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::flow::{ARCHIVE_LIMIT, World, confirmed};
use super::found::{self, Verified};
use super::marker::Channel;
use super::{Said, Step, Upgrade};

/// Miyu 发在 Release 里的包（打包施工单 v2 第一节第 2 条）：照这个名单查装了哪几个。
pub(crate) const PACKAGES: [&str; 6] = [
    "miyu-core",
    "miyu-tui",
    "miyu-webui",
    "miyu-applet",
    "miyu-agent",
    "miyu-agent-desktop",
];

/// 始终不分架构的元包（`linux-any`）。`miyu-agent-desktop` 在阶段一/二仍为分架构一体包，
/// 阶段三元包化后改为 `linux-any`；[`resolve_asset`] 同时识别这两种形态（施工 IR-4）。
const ANY_ARCH: [&str; 1] = ["miyu-agent"];

/// 桌面元包依赖的三个零件：旧一体版桌面用户升级到元包时，如清单里有对应零件则一并拉齐。
const DESKTOP_DEPS: [&str; 3] = ["miyu-core", "miyu-webui", "miyu-applet"];

/// 提权的程序。
const PKEXEC: &str = "/usr/bin/pkexec";

/// 问包管理器、装包：真跑的是 [`Real`]，测试换替身。
pub(crate) trait Host {
    /// 跑一条查询（绝对路径的程序加参数），交回标准输出；退出码不看（查不到的包也算查过）。跑不起来的交回原因。
    fn query(&self, program: &str, args: &[&str]) -> Result<String, String>;
    /// 跑装包的命令（第一个是程序），等它跑完，交回退出码；被信号杀掉的没有。跑不起来的交回原因。
    fn install(&self, argv: &[String]) -> Result<Option<i32>, String>;
    /// 起一个程序、不等它（施工 UP-7：交给 `msiexec` 以后马上退出）。跑不起来的交回原因。
    fn launch(&self, argv: &[String]) -> Result<(), String>;
    /// 这个程序（文件）在不在。
    fn has(&self, program: &str) -> bool;
    /// 是不是 root。
    fn root(&self) -> bool;
}

/// 系统包那一路：查、下、装。
pub(crate) fn run(args: &Upgrade, world: &mut World<'_>, channel: Channel) -> Said {
    let installed = match installed(world.host, channel) {
        Ok(installed) if installed.is_empty() => return Said::NoPackages,
        Ok(installed) => installed,
        Err(why) => return Said::Failed("query".to_string(), why),
    };
    let verified = match found::verified(args, world) {
        Ok(Some(verified)) => verified,
        Ok(None) => return Said::UpToDate(world.current.to_string()),
        Err(said) => return said,
    };
    let Some(arch) = world
        .target
        .and_then(|target| target.strip_prefix("linux-"))
    else {
        return Said::UnknownSystem(found::download_page());
    };
    let version = verified.release.version.to_string();
    let mut targets: Vec<&'static str> = installed;
    // 仅当目标发布的 miyu-agent-desktop 已是阶段三的无载荷元包（-linux-any.）时，才自动补齐
    // 三个零件包；阶段一/二的一体包（-linux-<arch>.）与三个零件包互斥，不能同时安装。
    if targets.contains(&"miyu-agent-desktop")
        && resolve_asset(
            &verified.sums,
            "miyu-agent-desktop",
            &version,
            arch,
            channel,
        )
        .is_some_and(|name| name.contains("-linux-any."))
    {
        for dep in DESKTOP_DEPS {
            if !targets.contains(&dep)
                && resolve_asset(&verified.sums, dep, &version, arch, channel).is_some()
            {
                targets.push(dep);
            }
        }
        // 保持 PACKAGES 定义的先后顺序（核心、零件在前，元包在后）。
        targets.sort_by_key(|pkg| PACKAGES.iter().position(|p| p == pkg).unwrap_or(usize::MAX));
    }
    let mut names = Vec::with_capacity(targets.len());
    for package in &targets {
        match resolve_asset(&verified.sums, package, &version, arch, channel) {
            Some(name) => names.push(name),
            None => {
                let expected = file_name(package, &version, arch, channel);
                return Said::MissingAsset(format!("SHA256SUMS: {expected}"));
            }
        }
    }
    if let Some(said) = confirmed(args, world, &verified.release.version) {
        return said;
    }
    let stage = world
        .temp
        .join(format!("miyu-upgrade-{version}-{}", std::process::id()));
    let files = match downloaded(world, &verified, &names, &stage) {
        Ok(files) => files,
        Err(said) => {
            remove(&stage);
            return said;
        }
    };
    (world.step)(Step::Installing);
    let argv = command(world.host, channel, &files);
    let ran = if world.host.root() {
        world.host.install(&argv)
    } else if world.host.has(PKEXEC) {
        let mut elevated = vec![PKEXEC.to_string()];
        elevated.extend(argv);
        world.host.install(&elevated)
    } else {
        // 下载的包留着：人照着这一条敲。
        return Said::NeedsRoot(format!("sudo {}", argv.join(" ")));
    };
    remove(&stage);
    match ran {
        Ok(Some(0)) => Said::Installed {
            from: world.current.to_string(),
            to: version,
            packages: targets.iter().map(|one| (*one).to_string()).collect(),
        },
        Ok(Some(126)) => Said::AuthCancelled,
        Ok(Some(127)) => Said::AuthFailed,
        Ok(Some(code)) => Said::Failed("install".to_string(), format!("exit status {code}")),
        Ok(None) => Said::Failed("install".to_string(), "killed by a signal".to_string()),
        Err(why) => Said::Failed("install".to_string(), why),
    }
}

/// 查询的输出里一行认成哪个包名：认不出的没有。
type Field = fn(&str) -> Option<&str>;

/// 装了名单里的哪几个，照名单的先后。查法：`dpkg-query` 的状态要是 `installed`；`rpm -q` 查不到的印「没装」，只认正好是包名的
/// 那一行；`pacman -Q` 查不到的说在标准错误上，认第一个词。别的包「提供」的名字不算（桌面版提供 `miyu-core`，装的还是桌面版）。
///
/// # Errors
///
/// 查询的程序跑不起来。
fn installed(host: &dyn Host, channel: Channel) -> Result<Vec<&'static str>, String> {
    let (program, mut args, field): (&str, Vec<&str>, Field) = match channel {
        Channel::Deb => (
            "/usr/bin/dpkg-query",
            vec!["-W", "-f=${Package}\t${db:Status-Status}\n"],
            |line| line.strip_suffix("\tinstalled"),
        ),
        Channel::Rpm => ("/usr/bin/rpm", vec!["-q", "--qf", "%{NAME}\n"], |line| {
            (!line.is_empty()).then_some(line)
        }),
        _ => ("/usr/bin/pacman", vec!["-Q"], |line| {
            line.split_whitespace().next()
        }),
    };
    args.extend(PACKAGES);
    let out = host.query(program, &args)?;
    let found: Vec<&str> = out
        .lines()
        .filter_map(|line| field(line.trim_end()))
        .collect();
    Ok(PACKAGES
        .into_iter()
        .filter(|package| found.contains(package))
        .collect())
}

/// Release 里这个包的文件名（打包施工单 v2 第一节第 2 条）：`<包>-<版本>-linux-<架构>.<后缀>`，终端版的虚包是 `linux-any`。版本照
/// 原样（`2026.11.0-rc.6`），不用各家的写法：`miyu upgrade` 照名字拼地址。
pub(crate) fn file_name(package: &str, version: &str, arch: &str, channel: Channel) -> String {
    let arch = if ANY_ARCH.contains(&package) {
        "any"
    } else {
        arch
    };
    let suffix = match channel {
        Channel::Deb => "deb",
        Channel::Rpm => "rpm",
        _ => "pkg.tar.zst",
    };
    format!("{package}-{version}-linux-{arch}.{suffix}")
}

/// 在 `SHA256SUMS` 里找这个包对应的文件名（施工 IR-4）：
/// 先找与核心同版本的精确文件名；若组件独立发版（自身版本号与核心不同），
/// 则按 `<包>-<数字开头的版本号>-linux-<架构>.<后缀>` 唯一匹配。
/// 对 `miyu-agent-desktop` 同时识别阶段一/二分架构一体包（`linux-<arch>`）与阶段三元包（`linux-any`）。
pub(crate) fn resolve_asset(
    sums: &str,
    package: &str,
    version: &str,
    arch: &str,
    channel: Channel,
) -> Option<String> {
    let effective_arch = if ANY_ARCH.contains(&package) {
        "any"
    } else {
        arch
    };
    if let Some(found) = resolve_for_arch(sums, package, version, effective_arch, channel) {
        return Some(found);
    }
    if package == "miyu-agent-desktop" && effective_arch != "any" {
        return resolve_for_arch(sums, package, version, "any", channel);
    }
    None
}

fn resolve_for_arch(
    sums: &str,
    package: &str,
    version: &str,
    effective_arch: &str,
    channel: Channel,
) -> Option<String> {
    let suffix = match channel {
        Channel::Deb => "deb",
        Channel::Rpm => "rpm",
        _ => "pkg.tar.zst",
    };
    let exact = format!("{package}-{version}-linux-{effective_arch}.{suffix}");
    if super::plan::hash_of(sums, &exact).is_some() {
        return Some(exact);
    }
    let prefix = format!("{package}-");
    let tail = format!("-linux-{effective_arch}.{suffix}");
    let mut matched = None;
    for line in sums.lines() {
        let Some((_, rest)) = line.trim().split_once(char::is_whitespace) else {
            continue;
        };
        let name = rest.trim_start().trim_start_matches('*');
        let Some(ver) = name
            .strip_prefix(&prefix)
            .and_then(|s| s.strip_suffix(&tail))
        else {
            continue;
        };
        if ver.is_empty()
            || !ver.bytes().next().is_some_and(|b| b.is_ascii_digit())
            || ver.contains('/')
            || ver.contains("-linux-")
        {
            continue;
        }
        if matched.is_some() {
            return None;
        }
        matched = Some(name.to_string());
    }
    matched
}

/// 下载每一个、对 SHA-256，写进 `stage`（建成别人也能进的目录：apt 照 `_apt` 用户读本地的包）。交回写下的文件。
fn downloaded(
    world: &mut World<'_>,
    verified: &Verified,
    names: &[String],
    stage: &Path,
) -> Result<Vec<PathBuf>, Said> {
    let failed = |error: io::Error| Said::Failed("stage".to_string(), error.to_string());
    fs::create_dir_all(stage).map_err(failed)?;
    open_to_all(stage).map_err(failed)?;
    let mut files = Vec::new();
    for name in names {
        (world.step)(Step::Downloading(name.clone()));
        let bytes = found::fetch_checked(world, verified, name, ARCHIVE_LIMIT)?;
        let file = stage.join(name);
        fs::write(&file, bytes).map_err(failed)?;
        files.push(file);
    }
    Ok(files)
}

/// 装包的命令（绝对路径，`pkexec` 只认绝对路径）：apt 用 `apt-get install -y`；rpm 系有 `dnf` 用 `dnf`，有 `zypper` 用 `zypper`
/// （本地的包没签名），都没有的 `rpm -U`；pacman 用 `pacman -U --noconfirm`。
fn command(host: &dyn Host, channel: Channel, files: &[PathBuf]) -> Vec<String> {
    let head: &[&str] = match channel {
        Channel::Deb => &["/usr/bin/apt-get", "install", "-y"],
        Channel::Rpm if host.has("/usr/bin/dnf") => &["/usr/bin/dnf", "install", "-y"],
        Channel::Rpm if host.has("/usr/bin/zypper") => &[
            "/usr/bin/zypper",
            "--non-interactive",
            "install",
            "--allow-unsigned-rpm",
        ],
        Channel::Rpm => &["/usr/bin/rpm", "-U"],
        _ => &["/usr/bin/pacman", "-U", "--noconfirm"],
    };
    head.iter()
        .map(|word| (*word).to_string())
        .chain(files.iter().map(|file| file.display().to_string()))
        .collect()
}

/// 目录建成别人也能进、能读（`0755`）。
#[cfg(unix)]
fn open_to_all(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755))
}

/// 同上：只有 Unix 有这一说，别处什么都不做。
#[cfg(not(unix))]
fn open_to_all(_dir: &Path) -> io::Result<()> {
    Ok(())
}

/// 删掉下载的包：删不掉的留在临时目录里，系统会清。
fn remove(stage: &Path) {
    if fs::remove_dir_all(stage).is_err() {
        // 留在系统的临时目录里，不碍事。
    }
}

/// 真的：照绝对路径跑程序。
pub(crate) struct Real;

impl Host for Real {
    fn query(&self, program: &str, args: &[&str]) -> Result<String, String> {
        let out = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|error| format!("{program}: {error}"))?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn install(&self, argv: &[String]) -> Result<Option<i32>, String> {
        let (program, rest) = argv.split_first().ok_or("empty command")?;
        let status = std::process::Command::new(program)
            .args(rest)
            .status()
            .map_err(|error| format!("{program}: {error}"))?;
        Ok(status.code())
    }

    fn launch(&self, argv: &[String]) -> Result<(), String> {
        let (program, rest) = argv.split_first().ok_or("empty command")?;
        std::process::Command::new(program)
            .args(rest)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|error| format!("{program}: {error}"))
    }

    fn has(&self, program: &str) -> bool {
        Path::new(program).exists()
    }

    fn root(&self) -> bool {
        #[cfg(unix)]
        {
            rustix::process::geteuid().is_root()
        }
        #[cfg(not(unix))]
        {
            false
        }
    }
}
