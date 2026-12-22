//! 导入原始包（施工 SE-1 下，设计 `58-会话导出和导入.md` 第二节）：先核对，再落盘；有一样不对整个拒，数据根里什么都不留
//! （blob 例外：先放进 blob 库的，没人引用、照 blob 的回收办）。
//!
//! 1. 清单：认得的格式版本（比 [`FORMAT`] 新的拒）；每一段、每一个 blob 在包里、字节数和 SHA-256 对得上。清单写了
//!    `transcript.md` 的它也一样（施工 SE-1 中下中），只核对、不导进来；清单没写的、包里多出来的文件不看。
//! 2. 每个会话的段：至少一段（审计 #025，施工 AU-P1：一段都没有的导进来只是一个空目录，开日志就是「没有」）；段名是 12 位数字加
//!    `.jsonl`、照名字排；每一行是一整行 JSON、序号从段名那一号起一条接一条；每一行里写成内容哈希的字，要么在包里的 blob 里，
//!    要么在清单的 `absent` 里。
//! 3. 段先写进会话目录旁边的暂存目录（名字点开头，不算会话），全部核对完再一个个改名进位置，各写一份 [`MARKER`]。
//! 4. 这个数据根里已经有同编号的会话：包里那几段是它日志的开头（一个字节不差）的，当已经导过、跳过；不是的整个拒
//!    （[`ImportError::Exists`]）。
//! 5. 回收处（`trashed`，数据根的 `root/trash/sessions/`）里有同编号的旧条目、这个数据根里没有活动的（施工 TRI-1）：旧条目的日志
//!    是包里这几段的开头（一样的也算）才导，不是的（导出以后又说过话再删的）整个拒（[`ImportError::Exists`]），导进来就丢了那几条。
//!    放行以后收掉旧条目是调的一方落盘以后的事（[`crate::trash::forget_superseded`]）。

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::ZipArchive;

use miyu_kernel::id::{ContentHash, Hasher, Seq, SessionId};

use super::{FORMAT, MANIFEST, Manifest, ManifestSession, TRANSCRIPT, hashes_in, segment_names};
use crate::blob::Blobs;
use crate::durable::{sync_all, sync_data_at, sync_dir};

/// 导进来的会话目录里放的标记：从哪个包来、是不是存档。日志一个字节不改：人格、场所照日志里写的。
pub const MARKER: &str = "imported.json";

/// 清单最多多大。
const MOST_MANIFEST: u64 = 16 << 20;

/// 一段最多多大：段的上限的两倍（`log::SEGMENT_LIMIT` 是写满了才开下一段，最后一批可能超一点）。
const MOST_SEGMENT: u64 = 2 * crate::log::SEGMENT_LIMIT;

/// [`MARKER`] 的内容。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    /// 只读存档：能翻、能搜，转成能接着聊的（[`super::unarchive()`]）以前不能接着说。
    pub archive: bool,
    /// 导它的核心的版本（清单的 `miyu`）。
    pub miyu: String,
    /// 导出的时刻（清单的 `exported`）。
    pub exported: String,
    /// 从只读存档转过来的（施工 ARC-1）：转的那一刻日志末尾的序号，记忆从它后面的开始抽取。没转过的没有这一格，以前写的也没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continued_after: Option<Seq>,
}

/// 导进来的。
#[derive(Debug, Clone)]
pub struct Imported {
    /// 清单。
    pub manifest: Manifest,
    /// 这一次新落盘的会话。
    pub added: Vec<SessionId>,
    /// 早就在的（导过了），跳过的。
    pub present: Vec<SessionId>,
}

/// 导入失败。
#[derive(Debug)]
pub enum ImportError {
    /// 不是认得的包：不是 ZIP、没有清单、清单读不懂、段名不对。
    Bad(String),
    /// 包里的东西和清单对不上：缺了、字节数或哈希不对、序号不连、引用了包里没有的 blob。
    Mismatch(String),
    /// 清单的格式版本比这个核心新。
    TooNew(u32),
    /// 这个数据根里已经有同编号、内容不一样的会话。
    Exists(SessionId),
    /// 读写出错。
    Io(io::Error),
}

impl From<io::Error> for ImportError {
    fn from(error: io::Error) -> ImportError {
        ImportError::Io(error)
    }
}

/// 读包 `bundle`，把会话导进 `sessions`（数据根的 `root/sessions/`），blob 放进 `blobs`，每个导进来的会话放一份
/// `marker` 的内容（`miyu`、`exported` 照清单填）；`trashed` 是回收处的会话目录（数据根的 `root/trash/sessions/`），只读、不改。
/// 见模块的说明。
///
/// # Errors
///
/// [`ImportError`]。失败时 `sessions` 里不多出任何会话。
pub fn import(
    bundle: &Path,
    sessions: &Path,
    trashed: &Path,
    blobs: &Blobs,
    marker: &Marker,
) -> Result<Imported, ImportError> {
    let mut archive = ZipArchive::new(File::open(bundle)?)
        .map_err(|error| ImportError::Bad(format!("not a zip: {error}")))?;
    let manifest = read_manifest(&mut archive)?;
    if manifest.format > FORMAT {
        return Err(ImportError::TooNew(manifest.format));
    }
    fs::create_dir_all(sessions)?;
    let staging = sessions.join(staging_name());
    fs::create_dir(&staging)?;
    let done = stage_and_place(
        &mut archive,
        &manifest,
        (sessions, trashed),
        &staging,
        blobs,
        marker,
    );
    // 暂存目录收不掉的（Windows 上还开着）不碍事：点开头，列会话时不认。
    drop(fs::remove_dir_all(&staging));
    done.map(|(added, present)| Imported {
        manifest,
        added,
        present,
    })
}

/// 核对、暂存、放 blob，最后改名进位置。
fn stage_and_place(
    archive: &mut ZipArchive<File>,
    manifest: &Manifest,
    (sessions, trashed): (&Path, &Path),
    staging: &Path,
    blobs: &Blobs,
    marker: &Marker,
) -> Result<(Vec<SessionId>, Vec<SessionId>), ImportError> {
    if let Some(transcript) = &manifest.transcript {
        check_transcript(archive, transcript)?;
    }
    let mut referenced = BTreeSet::new();
    for session in &manifest.sessions {
        stage_session(
            archive,
            session,
            &staging.join(session.id.as_str()),
            &mut referenced,
        )?;
    }
    let shipped: BTreeSet<&str> = manifest
        .blobs
        .iter()
        .map(|blob| blob.hash.as_str())
        .chain(manifest.absent.iter().map(ContentHash::as_str))
        .collect();
    if let Some(missing) = referenced
        .iter()
        .find(|hash| !shipped.contains(hash.as_str()))
    {
        return Err(ImportError::Mismatch(format!(
            "{missing} is referenced but not in the bundle"
        )));
    }
    let mut present = Vec::new();
    for session in &manifest.sessions {
        let at = sessions.join(session.id.as_str());
        if at.symlink_metadata().is_ok() {
            if !prefix_of(&staging.join(session.id.as_str()), &at, session)? {
                return Err(ImportError::Exists(session.id.clone()));
            }
            present.push(session.id.clone());
        } else if trashed_newer(trashed, &staging.join(session.id.as_str()), &session.id)? {
            return Err(ImportError::Exists(session.id.clone()));
        }
    }
    for blob in &manifest.blobs {
        put_blob(archive, blob, staging, blobs)?;
    }
    let mut added = Vec::new();
    let mut marker = marker.clone();
    marker.miyu.clone_from(&manifest.miyu);
    marker.exported.clone_from(&manifest.exported);
    for session in &manifest.sessions {
        if present.contains(&session.id) {
            continue;
        }
        let staged = staging.join(session.id.as_str());
        let mut one = marker.clone();
        one.archive |= session.archived;
        let text = serde_json::to_vec_pretty(&one).map_err(io::Error::other)?;
        // 写完先关上再改名：Windows 上目录里有开着的文件就挪不动（Access is denied）。
        {
            let written = staged.join(MARKER);
            let mut file = File::create(&written)?;
            file.write_all(&text)?;
            sync_all(&file, &written)?;
        }
        sync_dir(&staged)?;
        fs::rename(&staged, sessions.join(session.id.as_str()))?;
        added.push(session.id.clone());
    }
    sync_dir(sessions)?;
    Ok((added, present))
}

/// 读清单。
fn read_manifest(archive: &mut ZipArchive<File>) -> Result<Manifest, ImportError> {
    let entry = archive
        .by_name(MANIFEST)
        .map_err(|_| ImportError::Bad("no manifest.json".to_string()))?;
    let mut bytes = Vec::new();
    entry.take(MOST_MANIFEST + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MOST_MANIFEST {
        return Err(ImportError::Bad("manifest.json is too big".to_string()));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| ImportError::Bad(format!("manifest.json: {error}")))
}

/// 一个会话的各段：核对后写进 `dir`；收下每一行引用的内容哈希。
fn stage_session(
    archive: &mut ZipArchive<File>,
    session: &ManifestSession,
    dir: &Path,
    referenced: &mut BTreeSet<String>,
) -> Result<(), ImportError> {
    if session.segments.is_empty() {
        return Err(ImportError::Mismatch(format!(
            "{}: no segments",
            session.id
        )));
    }
    fs::create_dir(dir)?;
    let mut next: Option<u64> = None;
    for segment in &session.segments {
        let first = segment
            .name
            .strip_suffix(".jsonl")
            .filter(|stem| stem.len() == 12 && stem.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|stem| stem.parse::<u64>().ok())
            .filter(|first| *first > 0)
            .ok_or_else(|| ImportError::Bad(format!("bad segment name {}", segment.name)))?;
        if next.is_some_and(|next| next != first) {
            return Err(ImportError::Mismatch(format!(
                "{}: segments are not contiguous",
                session.id
            )));
        }
        let name = format!("sessions/{}/{}", session.id, segment.name);
        let bytes = read_entry(archive, &name, segment.bytes, MOST_SEGMENT)?;
        if ContentHash::of(&bytes) != segment.sha256 {
            return Err(ImportError::Mismatch(format!(
                "{name}: sha256 does not match"
            )));
        }
        let last = check_lines(&bytes, first, &name, referenced)?;
        next = Some(last + 1);
        let written = dir.join(&segment.name);
        let mut file = File::create(&written)?;
        file.write_all(&bytes)?;
        sync_all(&file, &written)?;
    }
    if session.upto.is_some_and(|upto| next != Some(upto + 1)) {
        return Err(ImportError::Mismatch(format!(
            "{}: upto does not match",
            session.id
        )));
    }
    sync_dir(dir)?;
    Ok(())
}

/// 一段的每一行：整行、JSON、序号从 `first` 起一条接一条；交回最后一条的序号。
fn check_lines(
    bytes: &[u8],
    first: u64,
    name: &str,
    referenced: &mut BTreeSet<String>,
) -> Result<u64, ImportError> {
    if bytes.last() != Some(&b'\n') {
        return Err(ImportError::Mismatch(format!(
            "{name}: does not end with a whole line"
        )));
    }
    let mut expected = first;
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let value: Value = serde_json::from_slice(line)
            .map_err(|error| ImportError::Mismatch(format!("{name}: line {expected}: {error}")))?;
        if value.get("seq").and_then(Value::as_u64) != Some(expected) {
            return Err(ImportError::Mismatch(format!(
                "{name}: expected seq {expected}"
            )));
        }
        hashes_in(&value, referenced);
        expected += 1;
    }
    Ok(expected - 1)
}

/// 包里一项的全部字节：要和清单说的一样长、不超过 `most`。
fn read_entry(
    archive: &mut ZipArchive<File>,
    name: &str,
    bytes: u64,
    most: u64,
) -> Result<Vec<u8>, ImportError> {
    if bytes > most {
        return Err(ImportError::Bad(format!("{name} is too big")));
    }
    let entry = archive
        .by_name(name)
        .map_err(|_| ImportError::Mismatch(format!("{name} is missing")))?;
    let mut read = Vec::with_capacity(usize::try_from(bytes).unwrap_or(0));
    entry.take(bytes + 1).read_to_end(&mut read)?;
    if read.len() as u64 != bytes {
        return Err(ImportError::Mismatch(format!(
            "{name}: size does not match"
        )));
    }
    Ok(read)
}

/// 人能直接看的那一份：边读边算哈希，不留在内存里（它可以比一段日志长）；字节数、哈希要和清单的一样。
fn check_transcript(
    archive: &mut ZipArchive<File>,
    transcript: &super::ManifestFile,
) -> Result<(), ImportError> {
    let mut entry = archive
        .by_name(TRANSCRIPT)
        .map_err(|_| ImportError::Mismatch(format!("{TRANSCRIPT} is missing")))?;
    let (mut digest, mut bytes, mut buffer) = (Hasher::default(), 0u64, vec![0u8; 64 * 1024]);
    loop {
        let n = entry.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
        bytes += n as u64;
        if bytes > transcript.bytes {
            break;
        }
    }
    if bytes != transcript.bytes {
        return Err(ImportError::Mismatch(format!(
            "{TRANSCRIPT}: size does not match"
        )));
    }
    if digest.finish() != transcript.sha256 {
        return Err(ImportError::Mismatch(format!(
            "{TRANSCRIPT}: sha256 does not match"
        )));
    }
    Ok(())
}

/// 一个 blob：解到暂存目录里的一个文件，边读边算哈希，再交给 blob 库存；对不上的拒。
fn put_blob(
    archive: &mut ZipArchive<File>,
    blob: &super::ManifestBlob,
    staging: &Path,
    blobs: &Blobs,
) -> Result<(), ImportError> {
    let name = format!("blobs/{}", blob.hash.hex());
    let mut entry = archive
        .by_name(&name)
        .map_err(|_| ImportError::Mismatch(format!("{name} is missing")))?;
    let path: PathBuf = staging.join("blob");
    let mut file = File::create(&path)?;
    let (mut hasher, mut copied, mut buffer) = (Hasher::default(), 0u64, vec![0u8; 64 * 1024]);
    loop {
        let n = entry.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        copied += n as u64;
        if copied > blob.bytes {
            return Err(ImportError::Mismatch(format!(
                "{name}: size does not match"
            )));
        }
        hasher.update(&buffer[..n]);
        file.write_all(&buffer[..n])?;
    }
    drop(file);
    if copied != blob.bytes || hasher.finish() != blob.hash {
        return Err(ImportError::Mismatch(format!(
            "{name}: does not match its hash"
        )));
    }
    let stored = blobs.put_file(&path, |_| {})?;
    fs::remove_file(&path)?;
    if stored != blob.hash {
        return Err(ImportError::Mismatch(format!(
            "{name}: does not match its hash"
        )));
    }
    // 导入是很少的事，照旧强制写盘（施工 IO-1）：`put_file` 平常不强制，导进来的段引用的 blob 断电没了，导进来的会话就缺图。
    // 能写地打开再同步：只读打开的 Windows 上报拒绝访问（施工 WIN-7）。
    let kept = blobs.path(&stored);
    sync_data_at(&kept)?;
    kept.parent().map_or(Ok(()), sync_dir)?;
    Ok(())
}

/// 暂存的这个会话（`staged`）是不是已经在的那一个（`at`）的开头：每一段一个字节不差（最后一段可以是已经在的那一段的开头）。
fn prefix_of(staged: &Path, at: &Path, session: &ManifestSession) -> io::Result<bool> {
    let existing = segment_names(at)?;
    for (n, segment) in session.segments.iter().enumerate() {
        if existing.get(n) != Some(&segment.name) {
            return Ok(false);
        }
        let ours = fs::read(staged.join(&segment.name))?;
        let theirs = fs::read(at.join(&segment.name))?;
        let last = n + 1 == session.segments.len();
        let same = if last {
            theirs.starts_with(&ours)
        } else {
            theirs == ours
        };
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 回收处 `trashed` 里有会话 `id` 的旧条目、它的日志却不是暂存的这几段（`staged`）的开头：导进来再收掉旧条目就丢了它多出来的
/// 那几条（施工 TRI-1）。回收处里没有的交回 `false`。
fn trashed_newer(trashed: &Path, staged: &Path, id: &SessionId) -> io::Result<bool> {
    let old = trashed.join(id.as_str());
    match old.symlink_metadata() {
        Ok(_) => not_a_head(&old, staged),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// [`trashed_newer`] 的后一半：回收处里真有同编号的才走到。
// 单拎成不内联的函数：导入时回收处里几乎从来没有同编号的，同 `trash.rs` 的 `sweep`（`perf.md`「排函数」）。
#[inline(never)]
fn not_a_head(old: &Path, staged: &Path) -> io::Result<bool> {
    Ok(!crate::trash::log_starts(old, staged)?)
}

/// 暂存目录的名字：点开头（不是会话编号，列会话时不认），带进程号和计数。
fn staging_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        ".import-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
