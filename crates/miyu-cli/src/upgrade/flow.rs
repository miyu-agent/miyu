//! `miyu upgrade` 怎么走（`internal/blueprint/cli/upgrade.md`「怎么走」）：认谁装的，照它分路。安装脚本装的自己升：找到要升到的
//! 发布、核对过（`found.rs`），下载压缩包、对 SHA-256，解开、查一遍、跑新的 `miyu --version`，再和装着的对换；发行版里的系统包
//! 照包管理器装同名的新版（`system.rs`，施工 UP-6）；`--check` 只看不升（`check.rs`）。哪一步不对都停下，暂存删掉，装着的不动。
//! 数据根一个字节都不碰。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use miyu_source::sign::PublicKey;

use super::found::{self, Verified};
use super::marker::{self, Bundle, Channel, MARKER, Marker};
use super::net::Net;
use super::plan::{self, Version};
use super::swap::{self, OLD, STAGE};
use super::system::Host;
use super::{Answer, Said, Step, Upgrade, check, desktop, system};
use crate::language::Language;

/// 压缩包最多多大。
pub(crate) const ARCHIVE_LIMIT: usize = 1 << 30;

/// 走一趟要的：都从外面给，测试换替身。
pub(crate) struct World<'a> {
    /// 跑着的 `miyu` 的真实位置（解开链接的）。
    pub(crate) exe: PathBuf,
    /// 下载。
    pub(crate) net: &'a dyn Net,
    /// 编进来的发版公钥。
    pub(crate) keys: Vec<PublicKey>,
    /// 这一种系统（`linux-x86_64` 这样），发的四种以外的没有。
    pub(crate) target: Option<&'static str>,
    /// 程序名的后缀：Windows 上 `.exe`。
    pub(crate) exe_suffix: &'static str,
    /// 现在这一版。
    pub(crate) current: Version,
    /// 跑 `<程序> --version`，交回它印的那一行。
    pub(crate) version_of: &'a dyn Fn(&Path) -> Result<String, String>,
    /// 问人要不要升：从哪一版到哪一版。
    pub(crate) ask: &'a mut dyn FnMut(&Version, &Version) -> Answer,
    /// 走到哪一步了，说给人听。
    pub(crate) step: &'a mut dyn FnMut(Step),
    /// 挪一样东西（真跑的是 `fs::rename`）。
    pub(crate) rename: &'a mut dyn FnMut(&Path, &Path) -> io::Result<()>,
    /// 系统包那一路问包管理器、装包（施工 UP-6）。
    pub(crate) host: &'a dyn Host,
    /// 系统包下载到哪个目录下（真跑的是系统的临时目录）。
    pub(crate) temp: PathBuf,
    /// 界面语言：Windows 上挑哪一种语言的 MSI（施工 UP-7）。
    pub(crate) language: Language,
}

/// 走一趟，交回要说的那一句。
pub(crate) fn run(args: &Upgrade, world: &mut World<'_>) -> Said {
    let Some(dir) = world.exe.parent().map(Path::to_path_buf) else {
        return Said::Failed("locate".to_string(), world.exe.display().to_string());
    };
    let marked = match marked(&dir, &world.exe, world.host) {
        Ok(marked) => marked,
        Err(said) => return said,
    };
    if args.check {
        return check::run(args, world, marked.map(|marker| marker.channel));
    }
    let Some(marker) = marked else {
        return Said::Unmarked(found::download_page());
    };
    match marker.channel {
        Channel::Aur | Channel::Brew | Channel::Cask => Said::PackageManager(marker.channel),
        Channel::Msi => desktop::windows::run(args, world),
        Channel::Dmg => desktop::macos::run(args, world),
        Channel::Deb | Channel::Rpm | Channel::Pacman => system::run(args, world, marker.channel),
        Channel::Script => script(args, world, &dir, marker.bundle),
    }
}

/// 读安装标记：没有标记的，在桌面版的 `.app` 里的照位置认（施工 UP-7，`marker::bundled`），别的（手工解开的压缩包）是 `None`；
/// 读不了、读不懂的交回要说的那一句。
fn marked(dir: &Path, exe: &Path, host: &dyn Host) -> Result<Option<Marker>, Said> {
    let file = dir.join(MARKER);
    match fs::read_to_string(&file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Ok(
                marker::bundled(exe, &|path| host.has(path)).map(|channel| Marker {
                    channel,
                    bundle: Bundle::Agent,
                }),
            )
        }
        Err(error) => Err(Said::BadMarker(file, error.to_string())),
        Ok(text) => marker::read(&text)
            .map(Some)
            .map_err(|why| Said::BadMarker(file, why)),
    }
}

/// 问一句（`--yes` 不问）：答升的交回没有，别的交回要说的那一句。
pub(crate) fn confirmed(args: &Upgrade, world: &mut World<'_>, to: &Version) -> Option<Said> {
    if args.yes {
        return None;
    }
    match (world.ask)(&world.current, to) {
        Answer::Yes => None,
        Answer::No => Some(Said::Cancelled),
        Answer::Closed => Some(Said::Unconfirmed),
    }
}

/// 安装脚本装在家目录的：照 `bundle` 挑终端版、只有核心的压缩包，自己换。
fn script(args: &Upgrade, world: &mut World<'_>, dir: &Path, bundle: Bundle) -> Said {
    swap::tidy(dir);
    let verified = match found::verified(args, world) {
        Ok(Some(verified)) => verified,
        Ok(None) => return Said::UpToDate(world.current.to_string()),
        Err(said) => return said,
    };
    let Some(target) = world.target else {
        return Said::UnknownSystem(found::download_page());
    };
    let name = plan::archive_name(&verified.release.version, target, bundle);
    if plan::hash_of(&verified.sums, &name).is_none() {
        return Said::MissingAsset(format!("SHA256SUMS: {name}"));
    }
    // 清单、签名核对过了才问（施工 UP-4）：问的是一个真能升的版本；压缩包几十 MB，答了升再下。
    if let Some(said) = confirmed(args, world, &verified.release.version) {
        return said;
    }
    let stage = dir.join(STAGE);
    match fs::create_dir(&stage) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            return Said::NotWritable(dir.to_path_buf());
        }
        Err(error) => return Said::Failed("stage".to_string(), error.to_string()),
    }
    let top = plan::archive_top(&verified.release.version, target, bundle);
    let said = staged(world, (dir, &stage), &verified, (&name, &top), bundle);
    if fs::remove_dir_all(&stage).is_err() {
        // 删不掉的下一次开头再删（`swap::tidy`）。
    }
    said
}

/// 有了暂存目录以后的几步：下载、对哈希、解开、查、对换。暂存由调用的一方删。
fn staged(
    world: &mut World<'_>,
    (dir, stage): (&Path, &Path),
    verified: &Verified,
    (name, top): (&str, &str),
    bundle: Bundle,
) -> Said {
    let version = &verified.release.version;
    (world.step)(Step::Downloading(name.to_string()));
    let bytes = match found::fetch_checked(world, verified, name, ARCHIVE_LIMIT) {
        Ok(bytes) => bytes,
        Err(said) => return said,
    };
    (world.step)(Step::Checking);
    let file = stage.join(name);
    if let Err(error) = fs::write(&file, &bytes) {
        return Said::Failed("write".to_string(), error.to_string());
    }
    let unpacked = stage.join("unpacked");
    if let Err(why) = swap::unpack(&file, &unpacked) {
        return Said::Failed("unpack".to_string(), why);
    }
    let top = unpacked.join(top);
    let missing = swap::missing(&top, world.exe_suffix, bundle);
    if !missing.is_empty() {
        return Said::BadPackage(missing);
    }
    let expected = format!("miyu {version}");
    match (world.version_of)(&top.join(format!("miyu{}", world.exe_suffix))) {
        Ok(said) if said.trim() == expected => {}
        Ok(said) => {
            return Said::WrongVersion {
                expected,
                said: said.trim().to_string(),
            };
        }
        Err(why) => return Said::Failed("run".to_string(), why),
    }
    (world.step)(Step::Replacing);
    let old = dir.join(format!("{OLD}{}", world.current));
    match swap::swap(dir, &top, &old, world.exe_suffix, world.rename) {
        Ok(swapped) => Said::Upgraded {
            from: world.current.to_string(),
            to: version.to_string(),
            left: swapped.left,
            kept: swapped.kept,
        },
        Err((step, why)) => Said::Failed(step, why),
    }
}
