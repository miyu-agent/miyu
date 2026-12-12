//! 附件（施工 3-9 三补，`internal/blueprint/protocol.md` 的 `blob.put`、`session.send`；`04-核心协议.md` 第九节）：人说话时
//! 附上的图片、文件。
//!
//! - [`put`]：`blob.put`，本机的头传路径、核心自己读，远程的头传内容；认是什么（[`miyu_tool::attachment`]），存成
//!   blob，回应给头看的几样。
//! - [`sent`]：`session.send`、`session.redo` 的 `attachments` 变成内容块：blob 要在，照内容再认一遍，块里的宽高、媒体类型
//!   都是核心自己量的；图片块、文件块都带着头交回来的名字（图片的施工 3-9 四补）。只有路径的一项（施工 AT-1，
//!   `path_only.rs`）不读、不查，记成一块 `path`。[`blocks`] 是回答提问、拒绝时附的：每一项都要 `blob`。
//! - [`images`]：`model.call` 的图照哈希变成图片块（施工 8-20）：blob 要在，照内容认，不是图的参数不对；不带
//!   名字。
//! - [`keep()`]：没有本机路径的附件落成会话目录里的文件，路径填回块里（施工 3-9 六补，`keep.rs`）。
//! - [`get`]：`blob.get`，分块读一个 blob（施工 W-6，`web-module.md`「七、分块读」）。
//!
//! 读文件、读 blob、存 blob 都碰磁盘，在阻塞线程里做。
//!
//! 认是什么（[`miyu_tool::attachment`]）、文件名和媒体类型怎么查（[`file_name`]、[`media_type`]）、存好了怎么拼回应
//! （[`reply`]）、一个最多几个字节（[`LIMIT`]）：这几样和分块上传（`uploads.rs`，施工 W-5）共用一份，不重写
//! 一遍（`web-module.md`「在哪」）。

use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};

use miyu_fs::{Boundary, Places, Zone, open_file, resolve, tilde};
use miyu_kernel::block::{Block, File, Image};
use miyu_kernel::id::{ContentHash, FileName, MediaType, SourcePath};
use miyu_store::blob::{BlobError, Blobs};
use miyu_store::root::DataRoot;

use crate::Core;
use crate::refusal::Refusal;
use miyu_tool::attachment::{Kind, fit, fit_sent};

mod grants;
mod keep;
mod look;
mod path_only;
mod reach;
pub(crate) use grants::Grants;
pub(crate) use keep::keep;
pub(crate) use look::images;
pub(crate) use path_only::{Sent, local_only};
pub(crate) use reach::reachable;

/// 一个附件最多几个字节：20 MiB。`blob.open` 的 `size` 也照这个数（施工 W-5，`uploads.rs`）。
pub(crate) use miyu_tool::attachment::LIMIT;

/// 运行日志的来源。
const TARGET: &str = "miyu::endpoint";

/// `blob.put` 的参数：`path`、`data` 正好写一个。
#[derive(Debug, Deserialize)]
pub(crate) struct PutParams {
    /// 本机的文件：绝对路径，或者 `~` 开头的。
    #[serde(default)]
    path: Option<String>,
    /// 文件的内容，base64。
    #[serde(default)]
    data: Option<String>,
    /// 文件名；不写的取路径的最后一段，传内容的必写。
    #[serde(default)]
    name: Option<String>,
    /// 媒体类型；不写的照内容认。
    #[serde(default)]
    media_type: Option<String>,
}

/// `session.send`、`session.redo` 的一个附件：`blob.put` 的回应，只看这三格；另可带原来的路径（施工 3-9 五补）。
#[derive(Debug, Deserialize)]
pub(crate) struct Attachment {
    blob: String,
    name: String,
    media_type: String,
    /// 原来在本机的哪儿：头 `blob.put` 传的那个路径。只查写法（[`SourcePath`]），不碰磁盘。
    #[serde(default)]
    path: Option<String>,
}

/// `blob.get` 的参数（施工 W-6）：`blob` 必写（内容哈希）；`offset` 不写是 0；`length` 不写是
/// [`miyu_fs::MAX_LENGTH`]，最多这个数，写 0 只问大小。
#[derive(Debug, Deserialize)]
pub(crate) struct GetParams {
    blob: String,
    /// 照哪个会话认读不读得到（施工 W-6 补，[`reach`]）；不写的照连接自己拿得到的。
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    offset: u64,
    #[serde(default = "default_length")]
    length: u64,
}

/// `blob.get` 不写 `length` 时读多少（施工 W-6，`fs.read` 同样的默认值在 `files.rs`）。
fn default_length() -> u64 {
    miyu_fs::MAX_LENGTH
}

/// 从哪来：本机的路径（文件名可以没写），或者头交来的内容和文件名。
enum Source {
    Path(String, Option<FileName>),
    Data(Vec<u8>, FileName),
}

/// 读、存要的几样：数据根、系统的家目录；调的是扩展的，它自己包目录的真实位置（施工 W-6 四补）。
struct Place {
    root: DataRoot,
    home: Option<PathBuf>,
    own: Option<PathBuf>,
}

/// `blob.put`：读、认、存进存处，回应 `blob`、`name`、`media_type`、`kind`，图片另带 `width`、`height`。
/// `package` 是存的扩展的包（人的连接没有）：存好了它拿得到这个 blob（施工 W-6 三补，[`Grants`]）。
pub(crate) async fn put(
    core: &Core,
    package: Option<&str>,
    params: PutParams,
) -> Result<Value, Refusal> {
    let name = params.name.as_deref().map(file_name).transpose()?;
    let given = params.media_type.as_deref().map(media_type).transpose()?;
    let source = match (params.path, params.data, name) {
        (Some(path), None, name) if Path::new(&path).is_absolute() || tilde(&path).is_some() => {
            Source::Path(path, name)
        }
        (None, Some(data), Some(name)) => Source::Data(
            STANDARD.decode(data).map_err(|_| Refusal::BAD_PARAMS)?,
            name,
        ),
        _ => return Err(Refusal::BAD_PARAMS),
    };
    let mut place = place(core);
    place.own = package.and_then(|package| own_folder(core, package));
    let (blob, reply) = blocking(move || put_blocking(&place, source, given)).await?;
    if let Some(package) = package {
        core.blob_grants.grant(package, &blob).await;
    }
    Ok(reply)
}

/// `session.answer` 的附件（施工 Q-A）变成内容块，照先后：每一项都是 `blob.put` 的回应。
pub(crate) async fn blocks(
    core: &Core,
    attachments: Vec<Attachment>,
) -> Result<Vec<Block>, Refusal> {
    sent(core, attachments.into_iter().map(Sent::Stored).collect()).await
}

/// 查过写法的一项：存进了 blob 的还要去读、去认；只有路径的已经是一块。
enum Wanted {
    Stored(ContentHash, FileName, MediaType, Option<SourcePath>),
    Ready(Block),
}

/// `session.send`、`session.redo`（施工 4-7 再补）的附件变成内容块，照先后；有 `blob` 的、只有路径的（施工 AT-1）混着
/// 也照写的先后。先把每一项的写法都查完，再读 blob；只有路径的不读、不查在不在。
pub(crate) async fn sent(core: &Core, attachments: Vec<Sent>) -> Result<Vec<Block>, Refusal> {
    let mut wanted = Vec::with_capacity(attachments.len());
    for attachment in attachments {
        let attachment = match attachment {
            Sent::Stored(attachment) => attachment,
            Sent::PathOnly(pointed) => {
                wanted.push(Wanted::Ready(pointed.block()?));
                continue;
            }
        };
        let blob = ContentHash::parse(&attachment.blob).map_err(|_| Refusal::BAD_PARAMS)?;
        let path = attachment
            .path
            .as_deref()
            .map(SourcePath::parse)
            .transpose()
            .map_err(|_| Refusal::BAD_PARAMS)?;
        wanted.push(Wanted::Stored(
            blob,
            file_name(&attachment.name)?,
            media_type(&attachment.media_type)?,
            path,
        ));
    }
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let place = place(core);
    blocking(move || {
        let blobs = Blobs::new(place.root.blobs());
        wanted
            .into_iter()
            .map(|one| match one {
                Wanted::Stored(blob, name, given, path) => block(&blobs, blob, name, given, path),
                Wanted::Ready(block) => Ok(block),
            })
            .collect()
    })
    .await
}

/// 块里引用的 blob：图片、文件的，照先后。
pub(crate) fn blobs_of(blocks: &[Block]) -> Vec<ContentHash> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Image(image) => Some(image.blob.clone()),
            Block::File(file) => Some(file.blob.clone()),
            _ => None,
        })
        .collect()
}

/// 取一个 blob：没有的 `unknown_attachment`，读不了的记一行、`internal_error`。
pub(crate) fn read_blob(blobs: &Blobs, blob: &ContentHash) -> Result<Vec<u8>, Refusal> {
    blobs.get(blob).map_err(|error| match error {
        BlobError::Missing(_) => Refusal::UNKNOWN_ATTACHMENT,
        error => {
            tracing::warn!(target: TARGET, blob = blob.as_str(), error = %error, "attachment not read");
            Refusal::INTERNAL
        }
    })
}

/// `blob.get`：分块读一个 blob（施工 W-6，`web-module.md`「七、分块读」第 1、12 条）：写了 `session` 的照那个会话认
/// （施工 W-6 补，谁读得到见 [`reach`]）；`caller` 是连接（扩展的带着包，人的连接没有）。扩展不写
/// `session` 的只读得到它拿得到的（施工 W-6 三补，[`Grants`]）。没有这个 blob、读不到：`unknown_blob`；`length` 超过
/// [`miyu_fs::MAX_LENGTH`]、会话编号不合写法：`bad_params`。
pub(crate) async fn get(
    core: &Core,
    caller: &crate::hello::Caller,
    params: GetParams,
) -> Result<Value, Refusal> {
    let package = caller.package.as_deref();
    if params.length > miyu_fs::MAX_LENGTH {
        return Err(Refusal::BAD_PARAMS);
    }
    let hash = ContentHash::parse(&params.blob).map_err(|_| Refusal::BAD_PARAMS)?;
    match &params.session {
        Some(session) => reach::check(core, (caller, package.is_some()), session, &hash).await?,
        None if package.is_some_and(|package| !core.blob_grants.holds(package, &hash)) => {
            return Err(Refusal::UNKNOWN_BLOB);
        }
        None => {}
    }
    let root = core.root.clone();
    // 人的连接、不带会话的，共用存处里没有的照人格目录里的图找（施工 P-20，`personas/media.rs`）
    let personas = (params.session.is_none() && package.is_none()).then(|| {
        (
            crate::personas::personas(core),
            core.root.persona_picture_cache(),
        )
    });
    blocking(move || get_blocking(&root, personas, &hash, (params.offset, params.length))).await
}

fn get_blocking(
    root: &DataRoot,
    personas: Option<(miyu_store::personas::Personas, std::path::PathBuf)>,
    hash: &ContentHash,
    (offset, length): (u64, u64),
) -> Result<Value, Refusal> {
    let blobs = Blobs::new(root.blobs());
    let read = match blobs.read_range(hash, offset, length) {
        Err(BlobError::Missing(_)) => personas
            .and_then(|(personas, state)| crate::personas::media::locate(&personas, &state, hash))
            .map(|path| {
                crate::personas::media::read_range(&path, offset, length).map_err(BlobError::Io)
            })
            .unwrap_or(Err(BlobError::Missing(hash.clone()))),
        read => read,
    };
    let (data, size) = read.map_err(|error| match error {
        BlobError::Missing(_) => Refusal::UNKNOWN_BLOB,
        error => {
            tracing::warn!(target: TARGET, error = %error, "blob not read");
            Refusal::INTERNAL
        }
    })?;
    Ok(json!({"data": STANDARD.encode(&data), "size": size}))
}

/// 一个附件造成一块：blob 要在，照内容再认一遍；名字照头交回来的，图片也带（施工 3-9 四补）；原来的路径照头交回来的
/// （施工 3-9 五补）。哪一边超过 2000 像素的图缩到 2000、另存成 blob，块照缩好的写（施工 IMG-1，[`fit_sent`]）。
fn block(
    blobs: &Blobs,
    blob: ContentHash,
    name: FileName,
    given: MediaType,
    path: Option<SourcePath>,
) -> Result<Block, Refusal> {
    let bytes = read_blob(blobs, &blob)?;
    let fitted = fit_sent(bytes, Some(given)).map_err(|_| Refusal::ATTACHMENT_TOO_BIG)?;
    let blob = match fitted.shrunk_from {
        None => blob,
        Some(_) => blobs.put(&fitted.bytes).map_err(|error| {
            tracing::warn!(target: TARGET, error = %error, "attachment not stored");
            Refusal::INTERNAL
        })?,
    };
    Ok(match fitted.kind {
        Kind::Image {
            media_type,
            width,
            height,
        } => Block::Image(Image {
            blob,
            name: Some(name),
            media_type,
            width,
            height,
            path,
        }),
        Kind::File { media_type } => Block::File(File {
            blob,
            name,
            media_type,
            path,
        }),
    })
}

/// 在阻塞线程里：读来源、认、存。
fn put_blocking(
    place: &Place,
    source: Source,
    given: Option<MediaType>,
) -> Result<(ContentHash, Value), Refusal> {
    let (bytes, name) = match source {
        Source::Data(bytes, name) => (bytes, name),
        Source::Path(path, name) => {
            let (bytes, real) = read(place, &path)?;
            let name = match name {
                Some(name) => name,
                None => last_segment(&path, &real)?,
            };
            (bytes, name)
        }
    };
    if bytes.len() as u64 > LIMIT {
        return Err(Refusal::ATTACHMENT_TOO_BIG);
    }
    // 超了上限的图存之前缩到上限以内（施工 I-S），缩不了的照旧太大。
    let fitted = fit(bytes, given).map_err(|_| Refusal::ATTACHMENT_TOO_BIG)?;
    let found = fitted.kind;
    let blob = Blobs::new(place.root.blobs())
        .put(&fitted.bytes)
        .map_err(|error| {
            tracing::warn!(target: TARGET, error = %error, "attachment not stored");
            Refusal::INTERNAL
        })?;
    let reply = reply(&blob, &name, found);
    Ok((blob, reply))
}

/// 存好了，拼回应：`blob`、`name`、`media_type`、`kind`，图片另带 `width`、`height`（第 5 条）。分块上传
/// `blob.close` 共用这一份（施工 W-5）。
pub(crate) fn reply(blob: &ContentHash, name: &FileName, found: Kind) -> Value {
    match found {
        Kind::Image {
            media_type,
            width,
            height,
        } => json!({
            "blob": blob.as_str(), "name": name.as_str(), "media_type": media_type.as_str(),
            "kind": "image", "width": width, "height": height,
        }),
        Kind::File { media_type } => json!({
            "blob": blob.as_str(), "name": name.as_str(), "media_type": media_type.as_str(),
            "kind": "file",
        }),
    }
}

/// 扩展 `package` 自己的包目录的真实位置（施工 W-6 四补，终端报的）：它带的图在那里，扩展本来就读得到，经 `path` 存它不用
/// 再绕 base64。找不到这个包、换不成真实位置的没有。
fn own_folder(core: &Core, package: &str) -> Option<PathBuf> {
    let packages = core.system_packages();
    let found = packages.iter().find(|found| found.id == package)?;
    std::fs::canonicalize(found.files_dir()).ok()
}

/// 读本机的一个文件，交回内容和它真实的位置：换成真实的位置，数据根里（工作区以外）的不给，调的扩展自己的包目录
/// 里的除外（真实位置在里面才算：包里的链接指到外面的照旧不给）；路上一层链接都不跟地打开，最多读到上限多一个字节。
fn read(place: &Place, path: &str) -> Result<(Vec<u8>, PathBuf), Refusal> {
    let real = resolve(Path::new("/"), place.home.as_deref(), path)
        .map_err(|_| Refusal::ATTACHMENT_UNREADABLE)?;
    let places = Places::here(
        place.root.workspace(),
        place.root.path().to_path_buf(),
        place.home.as_deref(),
    );
    let own = place.own.as_ref().is_some_and(|own| real.starts_with(own));
    if !own && Boundary::new(&places).zone(&real) == Zone::DataRoot {
        return Err(Refusal::ATTACHMENT_IN_DATA_ROOT);
    }
    let file = open_file(&real).map_err(|_| Refusal::ATTACHMENT_UNREADABLE)?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Refusal::ATTACHMENT_UNREADABLE)?;
    Ok((bytes, real))
}

/// 没写文件名的，取头写的路径的最后一段；没有的（例如以 `..` 结尾），取真实位置的最后一段。
fn last_segment(path: &str, real: &Path) -> Result<FileName, Refusal> {
    let segment = Path::new(path)
        .file_name()
        .or_else(|| real.file_name())
        .ok_or(Refusal::BAD_PARAMS)?;
    file_name(&segment.to_string_lossy())
}

/// 文件名合不合写法（`kernel/ids.md`）。分块上传 `blob.open` 共用这一份（施工 W-5）。
pub(crate) fn file_name(text: &str) -> Result<FileName, Refusal> {
    FileName::parse(text).map_err(|_| Refusal::BAD_PARAMS)
}

/// 媒体类型合不合写法（`kernel/ids.md`）。分块上传 `blob.open` 共用这一份（施工 W-5）。
pub(crate) fn media_type(text: &str) -> Result<MediaType, Refusal> {
    MediaType::parse(text).map_err(|_| Refusal::BAD_PARAMS)
}

fn place(core: &Core) -> Place {
    Place {
        root: core.root.clone(),
        home: core.home.clone(),
        own: None,
    }
}

/// 在阻塞线程里跑；崩了的是核心的问题。
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(target: TARGET, panic = error.is_panic(), "attachment panicked");
            Err(Refusal::INTERNAL)
        })
}
