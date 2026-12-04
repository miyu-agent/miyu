//! 两份内容之间的差异（施工 4-7 再补，`internal/blueprint/protocol/undo.md` 第 8 条；施工 9-6 三补从 `undo.rs` 抽出来，
//! `view.detail` 共用）：统一格式，上下文 3 行，每段 `@@ … @@` 那一行起头，接着是 ` `、`-`、`+` 开头的行；不带 `---`、`+++`
//! 那两行，文件结尾没有换行的也不加「没有换行」那一句。一边超过 1 MiB、不是 UTF-8、取不出来的算不出，说是哪一种。
//! 改了的文件两边的内容先用效果里写着的原文，没写、哈希对不上的再取 blob（施工 V-18，`protocol.md` 的 `view.detail` 第 1 条）。

use similar::TextDiff;

use miyu_kernel::event::FileChanged;
use miyu_kernel::id::ContentHash;
use miyu_store::blob::Blobs;

/// 一边最多多少字节：1 MiB，和执行器存不存 blob 是同一个数（施工 AUD-9）。
pub(crate) const MOST_BYTES: u64 = miyu_kernel::event::DIFF_MOST_BYTES;

/// 算不出差异的原因（`view.detail` 的 `skipped`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Skipped {
    /// 一边超过 [`MOST_BYTES`]。
    TooBig,
    /// 一边不是 UTF-8。
    Binary,
    /// 一边取不出来。
    Missing,
}

impl Skipped {
    /// 协议上的写法。
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Skipped::TooBig => "too_big",
            Skipped::Binary => "binary",
            Skipped::Missing => "missing",
        }
    }
}

/// 改了的文件改前、改后的内容：照 [`side`] 取，效果里写着、哈希对得上的原文先用。标着 `too_big` 的（有一边超过
/// [`MOST_BYTES`]、没存 blob）不取。
///
/// # Errors
///
/// 一边取不出来、超过 [`MOST_BYTES`]、标着 `too_big`。
pub(crate) fn sides(blobs: &Blobs, changed: &FileChanged) -> Result<(Vec<u8>, Vec<u8>), Skipped> {
    // 有一边长过上限、执行器只记了哈希（施工 AUD-9）：不去取，照太大说。
    if changed.too_big {
        return Err(Skipped::TooBig);
    }
    let then = match (&changed.before, &changed.before_text) {
        (Some(hash), Some(text)) if ContentHash::of(text.as_bytes()) == *hash => {
            text.as_bytes().to_vec()
        }
        (hash, _) => side(blobs, hash.as_ref())?,
    };
    let now = match &changed.after_text {
        Some(text) if ContentHash::of(text.as_bytes()) == changed.after => text.as_bytes().to_vec(),
        _ => side(blobs, Some(&changed.after))?,
    };
    Ok((then, now))
}

/// 整份差异：几行，照整份数的新增、删掉的行数。两边一样的 `lines` 是空的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lines {
    pub(crate) lines: Vec<String>,
    pub(crate) added: usize,
    pub(crate) removed: usize,
}

/// blob `hash` 的内容：没有 `hash`（`None`，新建的文件的改前）的照空的算。
///
/// # Errors
///
/// 取不出来、超过 [`MOST_BYTES`]。
pub(crate) fn side(blobs: &Blobs, hash: Option<&ContentHash>) -> Result<Vec<u8>, Skipped> {
    let bytes = match hash {
        None => Vec::new(),
        Some(hash) => blobs.get(hash).map_err(|_| Skipped::Missing)?,
    };
    match u64::try_from(bytes.len()).unwrap_or(u64::MAX) <= MOST_BYTES {
        true => Ok(bytes),
        false => Err(Skipped::TooBig),
    }
}

/// `then` 和 `now` 之间的整份差异。
///
/// # Errors
///
/// 一边不是 UTF-8。
pub(crate) fn unified(then: &[u8], now: &[u8]) -> Result<Lines, Skipped> {
    let (Ok(then), Ok(now)) = (std::str::from_utf8(then), std::str::from_utf8(now)) else {
        return Err(Skipped::Binary);
    };
    let text = TextDiff::from_lines(then, now)
        .unified_diff()
        .context_radius(3)
        .missing_newline_hint(false)
        .to_string();
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    let added = lines.iter().filter(|line| line.starts_with('+')).count();
    let removed = lines.iter().filter(|line| line.starts_with('-')).count();
    Ok(Lines {
        lines,
        added,
        removed,
    })
}

#[cfg(test)]
mod tests;
