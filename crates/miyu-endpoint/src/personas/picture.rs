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
mod source;
#[cfg(test)]
mod tests;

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

/// 查过的一次换图：哪一种，从哪拷、存成什么扩展名（`None` 是删掉），对照的版本。
pub(crate) struct Checked {
    picture: Picture,
    source: Option<(source::Source, &'static str)>,
    expect: Option<Option<String>>,
}

/// 查 `picture` 那一格：照哈希找到那一张（暂存的背景、共用的存处，`source.rs`），只读开头认格式，合规矩的才收。拒了的什么都
/// 不写（`persona.set` 先查它，再写别的）。
pub(crate) async fn check(
    core: &Core,
    picture: Picture,
    params: PictureParams,
) -> Result<Checked, Refusal> {
    let source = match (params.blob, params.unset) {
        (Some(blob), None) => {
            let hash = ContentHash::parse(&blob).map_err(|_| Refusal::BAD_PARAMS)?;
            let blobs = Blobs::new(core.root.blobs());
            let found = tokio::task::spawn_blocking(move || {
                let found = source::locate(&blobs, hash)?;
                let (head, size) = source::peek(&found)?;
                let extension = format::format(picture, &head, size)?;
                Ok::<_, Refusal>((found, extension))
            })
            .await
            .map_err(|_| Refusal::INTERNAL)??;
            Some(found)
        }
        (None, Some(true)) => None,
        _ => return Err(Refusal::BAD_PARAMS),
    };
    Ok(Checked {
        picture,
        source,
        expect: params.expect,
    })
}

/// `persona.set` 整个成了以后：用掉的暂存背景删掉（施工 P-20，回收）。共用存处里的不碰：别处可能引用着同一份内容。
pub(crate) fn consumed(blobs: &Blobs, pictures: &[Checked]) {
    for checked in pictures {
        if let Some((found, _)) = &checked.source
            && found.staged
        {
            blobs.drop_staged_background(&found.hash);
        }
    }
}

/// 写之前统一对照所有图的 `expect`（施工 P-21）：多张图一起写时，有一张对不上什么都不动。
pub(crate) fn check_expect(
    personas: &Personas,
    id: &str,
    pictures: &[Checked],
) -> Result<(), Refusal> {
    let dir = personas.home_dir(id);
    for checked in pictures {
        check_one_expect(&dir, checked)?;
    }
    Ok(())
}

/// 对照单张图的 `expect`。
fn check_one_expect(dir: &Path, checked: &Checked) -> Result<(), Refusal> {
    if let Some(expect) = &checked.expect {
        let current = checked.picture.in_dir(dir).as_deref().and_then(version_of);
        if &current != expect {
            return Err(Refusal::conflict("persona_conflict", Some(json!(current))));
        }
    }
    Ok(())
}

/// 把查过的写进人格 `id` 在你那一层的目录：先拷进临时文件、改名就位，再删旧扩展名。`expect` 对不上的
/// `persona_conflict`，什么都不动。
pub(crate) fn apply(personas: &Personas, id: &str, checked: &Checked) -> Result<(), Refusal> {
    let picture = checked.picture;
    let dir = personas.home_dir(id);
    check_one_expect(&dir, checked)?;
    replace(&dir, checked).map_err(|error| {
        tracing::warn!(target: TARGET, persona = id, picture = picture.field(), kind = ?error.kind(), "persona picture not written");
        Refusal::INTERNAL
    })
}

/// 把查过的写进目录 `dir`（施工 AV-1 从 [`apply`] 挪出来，你的头像同一个写法；施工 P-21 改成先拷进临时文件再就位）：
/// 删掉（`source` 为空）时删这一种图原有的文件和残留临时文件；换图时先清掉上一次中断留下的临时文件，完整拷进
/// 临时文件并改名就位，不同扩展名在就位后再删旧名字；拷贝或改名失败时删掉临时文件，旧图原样留着。
pub(crate) fn replace(dir: &Path, checked: &Checked) -> std::io::Result<()> {
    let picture = checked.picture;
    let Some((found, extension)) = &checked.source else {
        for name in picture.names() {
            remove_if_exists(&dir.join(name))?;
            discard_temp(&dir.join(format!(".{name}.tmp")));
        }
        return Ok(());
    };
    std::fs::create_dir_all(dir)?;
    for name in picture.names() {
        discard_temp(&dir.join(format!(".{name}.tmp")));
    }
    // 照文件拷（施工 P-20）：几十 MiB 的视频不经内存
    let field = picture.field();
    let target_name = format!("{field}.{extension}");
    let temporary = dir.join(format!(".{target_name}.tmp"));
    if let Err(error) = std::fs::copy(&found.path, &temporary)
        .and_then(|_| std::fs::rename(&temporary, dir.join(&target_name)))
    {
        discard_temp(&temporary);
        return Err(error);
    }
    for name in picture.names() {
        if *name != target_name {
            remove_if_exists(&dir.join(name))?;
        }
    }
    Ok(())
}

/// 删掉 `path`；本来就不在的不算错。
fn remove_if_exists(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// 清掉临时文件；本来就不在的忽略，删不掉的记一条警告。
fn discard_temp(path: &Path) {
    if let Err(error) = remove_if_exists(path) {
        tracing::warn!(target: TARGET, kind = ?error.kind(), "persona picture temp not removed");
    }
}

impl Checked {
    /// 写之前要对照的版本：没交的不对照，`Some(None)` 是「还没有」。
    pub(crate) fn expect(&self) -> Option<&Option<String>> {
        self.expect.as_ref()
    }
}

/// 图的版本：字节的 SHA-256 前 16 位十六进制；读不了的没有。一块块算（施工 P-20：背景可以到 100 MiB）。
pub(crate) fn version_of(path: &Path) -> Option<String> {
    let hash = super::glance::hashed(path).ok()?;
    Some(hash.hex()[..16].to_string())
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
/// 动图、视频（施工 P-19）可以有几十 MiB，一行装不下整张的 base64（协议一行最长 1 MiB 进核心，出来的一行也不该这么大）：交回这张
/// 的内容哈希 `blob`，头照 `blob.get` 分块读（共用的存处里没有的照人格目录里这一张读，施工 P-20，`media.rs`）、网页照它的 `/blob`
/// 地址直接放。版本、哈希照人格图片的缓存给（`glance.rs`），不每次整份读；整张的 `data` 只给不超过
/// [`miyu_tool::picture::MAX_BYTES`]（5 MiB）的图，以前的头照旧能用。
pub(crate) async fn read(
    core: &Core,
    picture: Picture,
    params: ReadParams,
) -> Result<Value, Refusal> {
    let personas = super::personas(core);
    let state = core.root.persona_picture_cache();
    tokio::task::spawn_blocking(move || {
        let found = personas
            .find(&params.persona)
            .map_err(|error| super::told(&error, None))?;
        let Some(path) = picture.of(&found) else {
            return Ok(Value::Null);
        };
        let seen = super::glance::look(&state, path, false).ok_or(Refusal::INTERNAL)?;
        let size = std::fs::metadata(path)
            .map_err(|_| Refusal::INTERNAL)?
            .len();
        let media_type =
            format::media_of(path.extension().and_then(|extension| extension.to_str()));
        let mut reply = json!({
            picture.field(): seen.version,
            "media_type": media_type,
            "size": size,
            "blob": seen.hash.as_str(),
        });
        if !media_type.starts_with("video/") && size <= MAX_BYTES {
            let bytes = std::fs::read(path).map_err(|_| Refusal::INTERNAL)?;
            reply["data"] = json!(STANDARD.encode(&bytes));
        }
        Ok(reply)
    })
    .await
    .map_err(|_| Refusal::INTERNAL)?
}
