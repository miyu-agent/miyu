//! 人格的图：头像（施工 P-5，`internal/blueprint/personas.md`「头像」，设计 `16-人格与预设.md` Y13）、背景图（施工 P-6，「主题色、
//! 背景图」，Y15）和深色背景图（施工 P-18）。一张 PNG、JPEG、WebP（背景图另收动图、视频，施工 P-19，`format.rs`），存在人格目录里，
//! 照层叠走。`persona.set` 的 `avatar`、
//! `background`、`background_dark` 换、删你那一层的；`persona.avatar`、`persona.background`、`persona.background_dark` 读；
//! `persona.list`、`persona.get` 带它们的版本，头照版本换缓存。几种只差名字和上限（[`Picture`]）。

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};

use miyu_kernel::id::ContentHash;
use miyu_store::blob::Blobs;
use miyu_store::personas::{
    AVATARS, BACKGROUNDS, BACKGROUNDS_DARK, Found, Personas, avatar_in, background_dark_in,
    background_in,
};
use miyu_tool::picture::MAX_BYTES;

use crate::Core;
use crate::refusal::Refusal;

mod format;

/// 运行日志的目标。
const TARGET: &str = "miyu::personas";

/// 人格的哪一种图。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picture {
    /// 头像：最大 1 MiB，宽、高都不超过 1024。
    Avatar,
    /// 背景图：最大 5 MiB（`blob.put` 收图的上限），宽、高都不超过 4096。
    Background,
    /// 深色背景图（施工 P-18）：上限、拒绝都同背景图，只差名字。
    BackgroundDark,
}

impl Picture {
    /// 协议里的名字：`persona.set` 的那一格、`persona.get` 的版本、读回来的那一格，也是文件名的开头。
    fn field(self) -> &'static str {
        match self {
            Picture::Avatar => "avatar",
            Picture::Background => "background",
            Picture::BackgroundDark => "background_dark",
        }
    }

    /// 同一层里认的文件名，照先后挑。
    fn names(self) -> &'static [&'static str] {
        match self {
            Picture::Avatar => &AVATARS,
            Picture::Background => &BACKGROUNDS,
            Picture::BackgroundDark => &BACKGROUNDS_DARK,
        }
    }

    /// 最大几个字节。
    fn max_bytes(self) -> usize {
        match self {
            Picture::Avatar => 1024 * 1024,
            Picture::Background | Picture::BackgroundDark => 5 * 1024 * 1024,
        }
    }

    /// 宽、高都不超过几个像素。
    fn max_side(self) -> u32 {
        match self {
            Picture::Avatar => 1024,
            Picture::Background | Picture::BackgroundDark => 4096,
        }
    }

    /// 不是这三种图。深色背景图用背景图的那一个（施工 P-18：给人看的字只说「背景图」，不分浅深）。
    fn not_image(self) -> Refusal {
        match self {
            Picture::Avatar => Refusal::AVATAR_NOT_IMAGE,
            Picture::Background | Picture::BackgroundDark => Refusal::BACKGROUND_NOT_IMAGE,
        }
    }

    /// 太大、太宽太高：`data` 是量到的和上限。
    fn too_big(self, measured: Value) -> Refusal {
        match self {
            Picture::Avatar => Refusal::avatar_too_big(measured),
            Picture::Background | Picture::BackgroundDark => Refusal::background_too_big(measured),
        }
    }

    /// 人格目录 `dir` 里的这一种图。
    fn in_dir(self, dir: &Path) -> Option<std::path::PathBuf> {
        match self {
            Picture::Avatar => avatar_in(dir),
            Picture::Background => background_in(dir),
            Picture::BackgroundDark => background_dark_in(dir),
        }
    }

    /// 叠好的人格的这一种图。
    pub(super) fn of(self, found: &Found) -> Option<&Path> {
        match self {
            Picture::Avatar => found.avatar.as_deref(),
            Picture::Background => found.background.as_deref(),
            Picture::BackgroundDark => found.background_dark.as_deref(),
        }
    }
}

/// `persona.set` 的 `avatar`、`background`、`background_dark`：`blob`、`unset` 正好写一个；`expect` 是 `persona.get` 给的版本，`null` 是「你那一层
/// 还没有」。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PictureParams {
    #[serde(default)]
    blob: Option<String>,
    #[serde(default)]
    unset: Option<bool>,
    #[serde(default, deserialize_with = "super::written")]
    expect: Option<Option<String>>,
}

/// 查过、读好了的一次换图：哪一种，要写的字节和扩展名（`None` 是删掉），对照的版本。
pub(crate) struct Checked {
    picture: Picture,
    bytes: Option<(Vec<u8>, &'static str)>,
    expect: Option<Option<String>>,
}

/// 查 `picture` 那一格：blob 读出来、照内容认，合规矩的才收。拒了的什么都不写
/// （`persona.set` 先查它，再写别的）。
pub(crate) async fn check(
    core: &Core,
    picture: Picture,
    params: PictureParams,
) -> Result<Checked, Refusal> {
    let bytes = match (params.blob, params.unset) {
        (Some(blob), None) => {
            let hash = ContentHash::parse(&blob).map_err(|_| Refusal::BAD_PARAMS)?;
            let (bytes, image) = crate::attach::picture(core, hash).await?;
            let extension = format::format(picture, &bytes, image)?;
            Some((bytes, extension))
        }
        (None, Some(true)) => None,
        _ => return Err(Refusal::BAD_PARAMS),
    };
    Ok(Checked {
        picture,
        bytes,
        expect: params.expect,
    })
}

/// 把查过的写进人格 `id` 在你那一层的目录：先删那一层原来的，再写新的（先写临时文件再改名）。`expect` 对不上的
/// `persona_conflict`，什么都不动。
pub(crate) fn apply(personas: &Personas, id: &str, checked: &Checked) -> Result<(), Refusal> {
    let picture = checked.picture;
    let dir = personas.home_dir(id);
    if let Some(expect) = &checked.expect {
        let current = picture.in_dir(&dir).as_deref().and_then(version_of);
        if &current != expect {
            return Err(Refusal::conflict("persona_conflict", Some(json!(current))));
        }
    }
    replace(&dir, checked).map_err(|error| {
        tracing::warn!(target: TARGET, persona = id, picture = picture.field(), kind = ?error.kind(), "persona picture not written");
        Refusal::INTERNAL
    })
}

/// 把查过的写进目录 `dir`（施工 AV-1 从 [`apply`] 挪出来，你的头像同一个写法）：先删这一种图原来的几个名字，再写新的（先写
/// 临时文件再改名）；删掉的不写。
pub(crate) fn replace(dir: &Path, checked: &Checked) -> std::io::Result<()> {
    let picture = checked.picture;
    if checked.bytes.is_some() {
        std::fs::create_dir_all(dir)?;
    }
    for name in picture.names() {
        match std::fs::remove_file(dir.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    if let Some((bytes, extension)) = &checked.bytes {
        let field = picture.field();
        let temporary = dir.join(format!(".{field}.{extension}.tmp"));
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(&temporary, dir.join(format!("{field}.{extension}")))?;
    }
    Ok(())
}

impl Checked {
    /// 写之前要对照的版本：没交的不对照，`Some(None)` 是「还没有」。
    pub(crate) fn expect(&self) -> Option<&Option<String>> {
        self.expect.as_ref()
    }
}

/// 图的版本：字节的 SHA-256 前 16 位十六进制；读不了的没有。
pub(crate) fn version_of(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(ContentHash::of(&bytes).hex()[..16].to_string())
}

/// 读出 `path` 那张图：`{"<avatar|background|background_dark>": <版本>, "media_type", "data"}`（施工 AV-1 起你的头像也照它）。
pub(crate) fn encoded(path: &Path, picture: Picture) -> std::io::Result<Value> {
    let bytes = std::fs::read(path)?;
    let media_type = format::media_of(path.extension().and_then(|extension| extension.to_str()));
    Ok(json!({
        picture.field(): ContentHash::of(&bytes).hex()[..16].to_string(),
        "media_type": media_type,
        "data": STANDARD.encode(&bytes),
    }))
}

/// `persona.avatar`、`persona.background`、`persona.background_dark` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReadParams {
    persona: String,
}

/// `persona.avatar`、`persona.background`、`persona.background_dark`：`{"<avatar|background|background_dark>": <版本>,
/// "media_type", "size", "blob", "data"}`；没有的回 `null`。
///
/// 动图、视频（施工 P-19）可以有几十 MiB，一行装不下整张的 base64（协议一行最长 1 MiB 进核心，出来的一行也不该这么大）：读的时候
/// 把这张存进 blob 存处（同一份内容只存一次），交回哈希 `blob`，头照 `blob.get` 分块读、网页照它的 `/blob` 地址直接放。整张的
/// `data` 只给不超过 [`miyu_tool::picture::MAX_BYTES`]（5 MiB）的图，以前的头照旧能用。
pub(crate) async fn read(
    core: &Core,
    picture: Picture,
    params: ReadParams,
) -> Result<Value, Refusal> {
    let personas = super::personas(core);
    let root = core.root.clone();
    tokio::task::spawn_blocking(move || {
        let found = personas
            .find(&params.persona)
            .map_err(|error| super::told(&error, None))?;
        let Some(path) = picture.of(&found) else {
            return Ok(Value::Null);
        };
        let bytes = std::fs::read(path).map_err(|_| Refusal::INTERNAL)?;
        let blob = Blobs::new(root.blobs()).put(&bytes).map_err(|error| {
            tracing::warn!(target: TARGET, kind = ?error.kind(), "persona picture not stored as a blob");
            Refusal::INTERNAL
        })?;
        let media_type = format::media_of(path.extension().and_then(|extension| extension.to_str()));
        let mut reply = json!({
            picture.field(): blob.hex()[..16].to_string(),
            "media_type": media_type,
            "size": bytes.len(),
            "blob": blob.as_str(),
        });
        if !media_type.starts_with("video/") && bytes.len() as u64 <= MAX_BYTES {
            reply["data"] = json!(STANDARD.encode(&bytes));
        }
        Ok(reply)
    })
    .await
    .map_err(|_| Refusal::INTERNAL)?
}
