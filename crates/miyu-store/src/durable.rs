//! 落盘的几件小事（`internal/designs/07-存储.md` 第四节「各平台的坑」）：同步目录；建数据根本身、写人指定位置的配置文件
//! 建目录时，新建的每一层都同步它的上一层。新建文件、新建目录、改名以后，上一层不同步，断电以后这一项可能没了。数据根里
//! 平常建的目录（会话、blob、后台命令的输出……）不同步上一层（施工 IO-1：平常不强制写盘），要强制写盘的那几处自己同步
//! 它们写的文件和所在的目录。
//! 先写临时文件再改名的，临时文件怎么建、叫什么、用不上了怎么删（blob、生成的文件、配置文件共用，施工 8-1 从 `blob.rs`
//! 挪来，名字施工 8-3 从 `generated.rs` 挪来）。
//!
//! 数据根里的东西只在数据根还在的时候建（施工 TMP-1，2026-10-28 主会话定）：要建的目录往上找不到数据根的标记
//! （[`crate::root::MARKER`]）的不建、报错（[`create_dir`]）。数据根被删了（测试的夹具删掉以后后台还在写、人删了还开着的核心的
//! 数据根），不再被后台写的那一下连上级目录一起建回来。建数据根本身、写人指定位置的配置文件用不认标记的
//! [`create_dir_anywhere`]。

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// 临时文件的名字最多换几次：撞上的都是崩溃留下的，换几次总能换开。
const TEMP_TRIES: u32 = 64;

/// 在数据根里建目录，连同缺的上层：已经有的不动；要建的，往上（连它自己）找得到数据根的标记才建，只建标记那一层下面的，
/// 数据根本身不建。不同步上一层（施工 IO-1）：断电丢了刚建的目录，里面的东西本来也没强制写盘。
///
/// 找到标记和建之间数据根被删掉了的（测试的夹具删了数据根，后台开库的这一下正好夹在中间），不连数据根一起建回来，报
/// `NotFound`（施工 TMP-1 再补：门禁「临时目录」偶尔剩一个只有 `index/recall/turns-_none.db` 的数据根）。
///
/// # Errors
///
/// 往上找不到数据根的标记、数据根已经不在了（`NotFound`，说的是哪个目录）；别的同 [`create_dir_anywhere`]。
pub(crate) fn create_dir(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    let Some(root) = data_root_of(dir) else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "{} is not inside a Miyu data root (no {} above it), not creating it",
                dir.display(),
                crate::root::MARKER
            ),
        ));
    };
    create_below(root, dir)
}

/// `dir` 往上（连它自己）头一个有数据根标记的那一层。
fn data_root_of(dir: &Path) -> Option<&Path> {
    dir.ancestors()
        .find(|above| fs::symlink_metadata(above.join(crate::root::MARKER)).is_ok())
}

/// 建数据根 `root` 下面缺的几层，一直到 `dir`；`root` 本身不建，不在了的报 `NotFound`。
fn create_below(root: &Path, dir: &Path) -> io::Result<()> {
    if dir == root {
        if root.is_dir() {
            return Ok(());
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "the Miyu data root {} is gone, not creating it again",
                root.display()
            ),
        ));
    }
    if dir.is_dir() {
        return Ok(());
    }
    let parent = dir.parent().unwrap_or(root);
    create_below(root, parent)?;
    make_one(dir).map(|_| ())
}

/// 建目录，连同缺的上层，不管在不在数据根里（建数据根本身、写人指定位置的配置文件）。新建的每一层都同步它的上一层，建
/// 目录这件事本身才算落盘；已经有的不动。
///
/// Unix 上新建的权限 0700，只有本人能进；已经有的不改：数据根可能是人自己建、自己设的，权限
/// 不对由 `miyu doctor` 报告（`22-命令行.md` 第五节）。Windows 上靠用户目录本身的访问控制。
///
/// # Errors
///
/// 建不了；该是目录的地方是个文件；同步不了。
pub(crate) fn create_dir_anywhere(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    let parent = dir.parent().filter(|parent| !parent.as_os_str().is_empty());
    if let Some(parent) = parent {
        create_dir_anywhere(parent)?;
    }
    match (make_one(dir)?, parent) {
        (true, Some(parent)) => sync_dir(parent),
        _ => Ok(()),
    }
}

/// 上一层已经有了，建 `dir` 这一层（Unix 上 0700），交回是不是这一下建的；同一时刻别处建好的也算成，交回假。
fn make_one(dir: &Path) -> io::Result<bool> {
    #[cfg(unix)]
    let created = {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(dir)
    };
    #[cfg(not(unix))]
    let created = fs::create_dir(dir);
    match created {
        Ok(()) => {}
        // 同一时刻别处建好的，也算。
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && dir.is_dir() => {
            return Ok(false);
        }
        Err(error) => return Err(error),
    }
    Ok(true)
}

/// 把在 `path` 的文件 `file` 的内容强制写到盘上（`sync_data`）。施工 IO-1 起平常不强制写盘，留下的几处（很少发生的：改配置、
/// 改密钥、信任、建数据根、导入导出、策略快照、日志换段……，`store.md` 第 4 条）都经这里、[`sync_all`]、[`sync_dir`]：打开
/// `testkit` 的构建记下强制写的是哪个文件（`testkit::forced_under`），测试照它数平常的写有没有强制写盘。
///
/// `file` 要是能写地打开的：Windows 上同步（`FlushFileBuffers`）要写权限，只读打开的报「拒绝访问」（施工 WIN-7）。已经
/// 写好、关上了的文件用 [`sync_data_at`]。
///
/// # Errors
///
/// 同步不了。
pub(crate) fn sync_data(file: &File, path: &Path) -> io::Result<()> {
    forced(path);
    file.sync_data()
}

/// 同 [`sync_data`]，文件自己打开：已经写好、关上了的（已经有了的策略快照、导入时存好的 blob）。照能写的打开，不截短、
/// 不改内容：只读打开的 Windows 上同步不了（施工 WIN-7：rc.8 起同样设置的第二个会话在 Windows 上造不出来）。
///
/// # Errors
///
/// 打不开（没有这个文件、没有写权限），或者同步不了。
pub(crate) fn sync_data_at(path: &Path) -> io::Result<()> {
    let file = OpenOptions::new().write(true).open(path)?;
    sync_data(&file, path)
}

/// 同 [`sync_data`]，连同文件的元数据（`sync_all`）。`file` 同样要是能写地打开的。
///
/// # Errors
///
/// 同步不了。
pub(crate) fn sync_all(file: &File, path: &Path) -> io::Result<()> {
    forced(path);
    file.sync_all()
}

/// 同步目录：新建文件、新建目录、改名以后做，这一项本身才算落盘。
///
/// # Errors
///
/// 打不开这个目录，或者同步不了。
#[cfg(unix)]
pub(crate) fn sync_dir(dir: &Path) -> io::Result<()> {
    forced(dir);
    fs::File::open(dir)?.sync_all()
}

/// Windows 上不用同步目录，也打不开目录来同步。
#[cfg(not(unix))]
pub(crate) fn sync_dir(_dir: &Path) -> io::Result<()> {
    Ok(())
}

/// 记下强制写了 `path`（打开 `testkit` 的构建）。
#[cfg(any(test, feature = "testkit"))]
fn forced(path: &Path) {
    crate::testkit::note_forced(path);
}

/// 平常的构建什么都不记。
#[cfg(not(any(test, feature = "testkit")))]
fn forced(_path: &Path) {}

/// 在 `dir` 里新建一个临时文件，名字照 `name` 起，只许新建。撞上崩溃留下的同名文件，换下一个名字。
///
/// # Errors
///
/// 建不了；一连 64 个名字都被占了。
pub(crate) fn create_temp(dir: &Path, name: impl FnMut() -> String) -> io::Result<(PathBuf, File)> {
    create_temp_with(dir, name, None)
}

/// 同 [`create_temp`]；给了 `mode` 的 Unix 上建的时候就是这几个权限位（再照 umask 收）：密钥文件的是 0600，只有本人能读写
/// （施工 8-5：不能有一瞬间是别人读得到的）；替换一份配置文件的照原来的（施工 SEC-3，外部审计 L-2：写完以前不比原来的宽）。
/// Windows 上靠目录继承的访问控制，照常建。
///
/// # Errors
///
/// 建不了；一连 64 个名字都被占了。
pub(crate) fn create_temp_with(
    dir: &Path,
    mut name: impl FnMut() -> String,
    mode: Option<u32>,
) -> io::Result<(PathBuf, File)> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(mode) = mode {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = mode;
    for _ in 0..TEMP_TRIES {
        let path = dir.join(name());
        match options.open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "{TEMP_TRIES} temporary file names in a row are taken in {}",
            dir.display()
        ),
    ))
}

/// 替换一份文件时的临时文件的名字：点开头（大多数系统上不显示），带上原来的名字 `name`、进程号和一个计数
/// （`.<文件名>.<进程号>-<计数>.tmp`，生成的文件、配置文件共用，施工 8-3 从 `generated.rs` 挪来）。
pub(crate) fn temp_name(name: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        ".{name}.{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// 名字是不是 [`temp_name`] 起的：`.<文件名>.<进程号>-<计数>.tmp`，进程号、计数都是数字，文件名不是空的。
pub(crate) fn is_temp_name(name: &str) -> bool {
    let Some(inner) = name
        .strip_prefix('.')
        .and_then(|rest| rest.strip_suffix(".tmp"))
    else {
        return false;
    };
    let Some((file, numbers)) = inner.rsplit_once('.') else {
        return false;
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    !file.is_empty()
        && numbers
            .split_once('-')
            .is_some_and(|(pid, count)| digits(pid) && digits(count))
}

/// 删掉目录 `dir` 里崩了留下的临时文件（施工 AS-11）：名字是 [`temp_name`] 起的那种、是普通文件、最后改动在 `now` 之前
/// 满 `age` 的。刚写的不碰（说不定是别的程序正在写），认不出的名字一个都不碰。交回删掉了哪几个；删不掉的说在哪、为什么。
///
/// # Errors
///
/// 目录读不了（没有这个目录的当没有，交回空的）。
pub(crate) fn sweep_temps(
    dir: &Path,
    now: std::time::SystemTime,
    age: std::time::Duration,
) -> io::Result<Swept> {
    let mut swept = Swept::default();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(swept),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if !is_temp_name(&name) {
            continue;
        }
        let Ok(metadata) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        let old_enough = metadata
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|since| since >= age);
        if !metadata.is_file() || !old_enough {
            continue;
        }
        match fs::remove_file(entry.path()) {
            Ok(()) => swept.removed.push(entry.path()),
            Err(error) => swept.failed.push((entry.path(), error)),
        }
    }
    Ok(swept)
}

/// [`crate::config_file::sweep_temps`] 的结果。
#[derive(Debug, Default)]
pub struct Swept {
    /// 删掉了的。
    pub removed: Vec<PathBuf>,
    /// 删不掉的：在哪，为什么。
    pub failed: Vec<(PathBuf, io::Error)>,
}

/// 删掉用不上的临时文件。
#[expect(
    clippy::let_underscore_must_use,
    reason = "删不掉就留着，不耽误这一次：blob 的由回收清，生成的文件的留在旁边"
)]
pub(crate) fn discard(temp: &Path) {
    let _ = fs::remove_file(temp);
}

#[cfg(test)]
mod tests;
