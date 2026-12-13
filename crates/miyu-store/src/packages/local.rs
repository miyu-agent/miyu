//! 本地库（施工 F-8 中上，设计 `31-软件包.md` 第四节，照 pacman 的 `local/`）：家目录里装的每个包记一份，放在
//! `<数据根>/var/lib/packages/<编号>/`（设计 55；`packages` 是保留的编号，不会和包自己放状态的 `var/lib/<编号>/` 撞上）。
//!
//! - `desc`：一个 JSON 对象，编号、版本（清单写了的）、装的时刻、从哪装的（核心起来时补的是空的）、总字节数；施工 PK-6 起另记
//!   是怎么来的（[`Kind`]：官方的、社区的、本机文件）。
//! - `files`：一个文件一行 `<SHA-256> <字节数> <相对包目录的路径>`，路径用 `/` 分开，照路径排；路径放最后，带空格也认得。
//!
//! 出厂的包不进本地库：资源目录归系统的包管理。写的时候整份先写进点开头的暂存处再换上。

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// 本地库在 `var/lib/` 下的名字（保留的编号，[`crate::root::RESERVED`]）。
pub const LOCAL: &str = "packages";

/// 一个包的信息（`desc`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Desc {
    /// 编号。
    pub id: String,
    /// 版本，清单写了的才有；只给人看，不比大小。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// 装的时刻（内核时刻的写法）。
    pub installed: String,
    /// 从哪个路径装的；核心起来时给以前装的补的是空的。
    #[serde(default)]
    pub source: String,
    /// 包目录里所有文件加起来多少字节。
    pub size: u64,
    /// 从软件源装的：来源仓库（`github.com/<owner>/<repo>`，施工 G-4 上）；从本机文件夹、包文件装的没有。升级照它判断
    /// 来源变没变、碰不碰（设计 37 第四节第 6 条）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// 从哪个软件源装的（施工 U23 下下）：配置里起的名字；官方的、不是从软件源装的没有。升级照它找那个源，源删了的不换到
    /// 别的源上（换源就是换信任的对象）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feed: Option<String>,
    /// 是怎么来的（施工 PK-6，设计 `61-装包说清来源和能力.md`）：装的时候照 PK-3 上看一眼的 `source` 记。PK-6 以前装的没有这一格，
    /// 核心起来时照能推出来的推一次、写回（`miyu-endpoint` 的 `local::infer`），推不出来的一直没有，协议上说 `unknown`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// 是不是经官方软件源升级出厂组件时写下的受管覆盖副本（施工 IR-2，设计 `74-组件独立发版.md` IR3）。
    /// 只有这种副本参与自动版本选择与回退；用户主动安装的 `home` 包不标此格，保留原有无条件覆盖语义。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub managed_overlay: bool,
}

/// 家目录里的一个包是怎么来的（施工 PK-6）：取值同 PK-3 上看一眼的 `source` 里家目录那几种。出厂的、系统加装的不进本地库，
/// 照它在哪一层算。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// 从官方软件源装的、官方收录的。
    Official,
    /// 从软件源装的、社区收录的（官方源里的社区包，和配置里自己加的源里的）。
    Community,
    /// 从本机的包文件夹、包文件装的。
    File,
}

impl Kind {
    /// 协议上的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Official => "official",
            Kind::Community => "community",
            Kind::File => "file",
        }
    }
}

/// 包目录里的一个文件（`files` 的一行）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// 相对包目录的路径，用 `/` 分开。
    pub path: String,
    /// 内容的 SHA-256，64 位小写十六进制。
    pub sha256: String,
    /// 字节数。
    pub size: u64,
}

/// 扫一遍包目录 `folder`：每个文件的路径、哈希、大小，照路径排。链接照它指的读（装的时候已经照内容拷过来了）。
///
/// # Errors
///
/// 目录、文件读不了。
pub fn scan(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    walk(folder, "", &mut entries)?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<Entry>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = match prefix {
            "" => name,
            _ => format!("{prefix}/{name}"),
        };
        if fs::metadata(entry.path())?.is_dir() {
            walk(&entry.path(), &path, out)?;
        } else {
            let bytes = fs::read(entry.path())?;
            out.push(Entry {
                path,
                sha256: hex(&Sha256::digest(&bytes)),
                size: bytes.len() as u64,
            });
        }
    }
    Ok(())
}

/// 小写十六进制。
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// 本地库 `root`（`var/lib/packages`）里记下包 `desc.id`：整份先写进 `.<编号>.new` 再换上。
///
/// # Errors
///
/// 建不了目录、写不进、换不上。
pub fn write(root: &Path, desc: &Desc, files: &[Entry]) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let staged = root.join(format!(".{}.new", desc.id));
    if staged.exists() {
        fs::remove_dir_all(&staged)?;
    }
    fs::create_dir_all(&staged)?;
    let json = serde_json::to_string(desc).map_err(io::Error::other)?;
    fs::write(staged.join("desc"), json + "\n")?;
    let lines: String = files
        .iter()
        .map(|file| format!("{} {} {}\n", file.sha256, file.size, file.path))
        .collect();
    fs::write(staged.join("files"), lines)?;
    let target = root.join(&desc.id);
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    fs::rename(&staged, &target)
}

/// 只换包 `desc.id` 的 `desc`，文件清单不动（施工 PK-6：核心起来时推出来是怎么来的，写回去）：整份先写进旁边的 `.desc.new`
/// 再换上，不会半写。这个包还没记的不写。
///
/// # Errors
///
/// 这个包没记过；写不进、换不上。
pub fn rewrite_desc(root: &Path, desc: &Desc) -> io::Result<()> {
    let dir = root.join(&desc.id);
    if !dir.join("desc").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "package not recorded",
        ));
    }
    let staged = dir.join(".desc.new");
    let json = serde_json::to_string(desc).map_err(io::Error::other)?;
    fs::write(&staged, json + "\n")?;
    fs::rename(&staged, dir.join("desc"))
}

/// 包 `id` 的 `desc`，不读文件清单（施工 PK-3 上：装之前照它判断来路变没变）。没记的、读不了的没有。
pub fn desc(root: &Path, id: &str) -> Option<Desc> {
    let text = fs::read_to_string(root.join(id).join("desc")).ok()?;
    serde_json::from_str(&text).ok()
}

/// 包 `id` 装的时候记下的来源仓库（施工 F-12：信息页写「从官方软件源装的」）：只读 `desc`，不读文件清单。没记的、读不了的没有。
pub fn origin(root: &Path, id: &str) -> Option<String> {
    desc(root, id)?.origin
}

/// 包 `id` 装的时刻（施工 PG-1：预设页照装的先后排）：只读 `desc`。没记的、读不了的没有。
pub fn installed(root: &Path, id: &str) -> Option<String> {
    Some(desc(root, id)?.installed)
}

/// 读本地库 `root` 里的包 `id`；没记的、读不懂的没有。
pub fn read(root: &Path, id: &str) -> Option<(Desc, Vec<Entry>)> {
    let dir = root.join(id);
    let desc: Desc = serde_json::from_str(&fs::read_to_string(dir.join("desc")).ok()?).ok()?;
    let files = fs::read_to_string(dir.join("files"))
        .ok()?
        .lines()
        .map(line)
        .collect::<Option<Vec<Entry>>>()?;
    Some((desc, files))
}

/// `files` 的一行。
fn line(text: &str) -> Option<Entry> {
    let mut parts = text.splitn(3, ' ');
    let sha256 = parts.next()?.to_string();
    let size = parts.next()?.parse().ok()?;
    let path = parts.next()?.to_string();
    (sha256.len() == 64 && !path.is_empty()).then_some(Entry { path, sha256, size })
}

/// 删掉本地库 `root` 里的包 `id`；没记的不算错。
///
/// # Errors
///
/// 删不掉。
pub fn remove(root: &Path, id: &str) -> io::Result<()> {
    match fs::remove_dir_all(root.join(id)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// 本地库 `root` 里记了哪几个包，照编号排。目录读不了的当没有。
pub fn ids(root: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|id| crate::personas::valid(id))
        .collect();
    ids.sort();
    ids
}

/// 一个包的总字节数。
pub fn size(files: &[Entry]) -> u64 {
    files.iter().map(|file| file.size).sum()
}

#[cfg(test)]
mod tests;
