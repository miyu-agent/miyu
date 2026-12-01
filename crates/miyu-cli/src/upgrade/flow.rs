//! `miyu upgrade` 怎么走（`internal/blueprint/cli/upgrade.md`「怎么走」）：认谁装的，照它分路。安装脚本装的自己升（`script.rs`：
//! 找到要升到的发布、核对过，新版整份解进 `releases/<版本>/`、换 `current`，施工 UP-8）；发行版里的系统包照包管理器装同名的新版
//! （`system.rs`，施工 UP-6）；桌面版的 MSI、dmg 在 `desktop.rs`（施工 UP-7）；`--check` 只看不升（`check.rs`）；`--rollback` 把安装
//! 脚本的 `current` 指回上一版（`script.rs`，施工 UP-8）。哪一步不对都停下，暂存删掉，装着的不动。数据根一个字节都不碰。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use miyu_source::sign::PublicKey;

use super::found;
use super::marker::{self, Bundle, Channel, MARKER, Marker};
use super::net::Net;
use super::plan::Version;
use super::system::Host;
use super::{Answer, Said, Step, Upgrade, check, desktop, script, system};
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
    /// 让安装脚本的 `current` 指向 `releases/<版本>`（施工 UP-8；真跑的是 `releases::point`）：顶层、版本。
    pub(crate) point: &'a mut dyn FnMut(&Path, &str) -> io::Result<()>,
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
    if args.rollback {
        return script::rollback(world, marked.map(|marker| marker.channel));
    }
    if args.check {
        return check::run(args, world, marked.map(|marker| marker.channel));
    }
    let Some(marker) = marked else {
        return Said::Unmarked(found::download_page());
    };
    match marker.channel {
        Channel::Brew | Channel::Cask => Said::PackageManager(marker.channel),
        Channel::Msi => desktop::windows::run(args, world),
        Channel::Dmg => desktop::macos::run(args, world),
        Channel::Deb | Channel::Rpm | Channel::Pacman => system::run(args, world, marker.channel),
        // AUR 的 PKGBUILD 和发行页里的 pacman 包装的是同样的东西：照 pacman 的那一路升。
        Channel::Aur => system::run(args, world, Channel::Pacman),
        Channel::Script => script::run(args, world, &dir, marker.bundle),
    }
}

/// 读安装标记：先看程序旁边；程序在安装脚本的 `releases/<版本>/` 里的看顶层（施工 UP-8，`miyu_store::releases`）。没有标记的，
/// 在桌面版的 `.app` 里的照位置认（施工 UP-7，`marker::bundled`），别的（手工解开的压缩包）是 `None`；读不了、读不懂的交回要说的
/// 那一句。
fn marked(dir: &Path, exe: &Path, host: &dyn Host) -> Result<Option<Marker>, Said> {
    let beside = dir.join(MARKER);
    let file = match (beside.exists(), miyu_store::releases::top_of(exe)) {
        (false, Some(top)) => top.join(MARKER),
        _ => beside,
    };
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
