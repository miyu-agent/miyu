//! 档案里另配的头（`internal/blueprint/models.md`「怎么走」第一条第 4 条、第八条第 1 条，施工 8-14）：值是模板，会话那一格是
//! `{session_digest}`——26 位小写十六进制，照 opencode 的会话编号的样子：前 12 位是种子的时间照 opencode 的倒序编法，
//! 后 14 位是种子的 SHA-256 的十六进制前 14 位（施工 8-14 补：Zen 的免费档查前 12 位，乱码的一律 403）。种子是会话编号（同一个
//! 会话重启以后还是它，UUIDv7 里带着造它的时间），一次性调用是用途，`provider.test` 是固定的 `provider.test`；不是 UUIDv7 的
//! 照一个固定的时间。
//!
//! 施工 PH-1 起还认 `{secret:<名字>}`、`{env:<变量>}`：令牌照 `key` 的写法放进密钥文件、环境变量，配置里、`config.changed` 的
//! 留痕里、`config.get` 交给头的只有占位，发请求的那一刻才换成真值。别的 `{…}` 读配置、读档案时就报错，报错不带值。
//!
//! 施工 PH-3 起还认 `{model}`、`{context_window}`、`{max_output}`：照这一次请求的实际值填，没有值的整条头不发
//! （[`Filled::finish`]，`headers/request.rs`）。
//!
//! 施工 RCA-2 起，Responses 的会话标识也照同一个种子算（[`responses_thread`]，`headers/thread.rs`）。
//!
//! 换好的头由路由挂到端点上（`miyu-session` 的 `route/choice.rs`、`route/probe.rs`），HTTP 执行器照端点另配的头发。

use miyu_config::secret::{Reference, Secret};
use sha2::{Digest, Sha256};

mod request;
mod thread;

use request::Part;
pub use request::{Field, Filled, Sent};
pub use thread::responses_thread;

/// 模板里照种子换的那一个字段。
pub const SESSION_DIGEST: &str = "{session_digest}";

/// `provider.test` 用的种子：不属于哪个会话，固定一个。
pub const PROBE_SEED: &str = "provider.test";

/// 种子不是 UUIDv7 的照这个时间编前 12 位：2026-01-01T00:00:00Z 的毫秒数。固定的，同一个种子同一个值。
pub const FIXED_MS: u64 = 1_767_225_600_000;

/// 种子 `seed` 的摘要：前 12 位是时间（[`time_part`]），后 14 位是 SHA-256 的十六进制前 14 位。
pub fn digest(seed: &str) -> String {
    let hash = Sha256::digest(seed.as_bytes());
    let hex: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}{}",
        time_part(uuid_v7_ms(seed).unwrap_or(FIXED_MS)),
        &hex[..14]
    )
}

/// 毫秒数 `ms` 照 opencode 的会话编号的前 12 位编：`ms × 4096` 按位取反，留低 48 位，写成 12 位十六进制（opencode 的
/// `Identifier.descending`，计数器是 0）。
pub fn time_part(ms: u64) -> String {
    let descending = !ms.wrapping_mul(0x1000) & 0xFFFF_FFFF_FFFF;
    format!("{descending:012x}")
}

/// `seed` 是 UUIDv7（`xxxxxxxx-xxxx-7xxx-…`）的，交回它前 48 位记的毫秒数；别的没有（前 12 位不是十六进制的解析不出来）。
fn uuid_v7_ms(seed: &str) -> Option<u64> {
    let hex: String = seed.chars().filter(|c| *c != '-').collect();
    match seed.len() == 36 && hex.len() == 32 && hex.as_bytes()[12] == b'7' {
        true => u64::from_str_radix(&hex[..12], 16).ok(),
        false => None,
    }
}

/// 模板里能写的几种占位，报错时照它说（不带值）。
const KNOWN: &str =
    "{session_digest}, {model}, {context_window}, {max_output}, {secret:<name>}, {env:<name>}";

/// 不许手写的头（施工 PH-1，不分大小写）：HTTP 执行器、驱动自己写的，盖了请求就发不对。
pub const RESERVED: [&str; 6] = [
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "content-type",
    "accept",
];

/// 模板里的一段：照写的字，或者一个占位。
enum Piece<'a> {
    /// 照写的字。
    Text(&'a str),
    /// `{session_digest}`。
    Digest,
    /// `{secret:<名字>}`、`{env:<变量>}`（施工 PH-1）：发之前照 `key` 的取法换成真值。
    Reference(Reference),
    /// `{model}`、`{context_window}`、`{max_output}`（施工 PH-3）：真发的那一刻照这一次请求填。
    Field(Field),
}

/// 把模板 `template` 切成段。认不出的占位、没配对的括号交回原话：只说第几个占位、哪一种毛病，不带模板里的任何一段（值里可能
/// 就是令牌，施工 PH-1）。
fn pieces(template: &str) -> Result<Vec<Piece<'_>>, String> {
    let mut pieces = Vec::new();
    let mut rest = template;
    let mut nth = 0;
    let unpaired = || format!("a brace is not paired (only {KNOWN} go in braces)");
    while let Some(open) = rest.find(['{', '}']) {
        if rest[open..].starts_with('}') {
            return Err(unpaired());
        }
        let inside = &rest[open + 1..];
        let close = inside.find(['{', '}']).ok_or_else(unpaired)?;
        if inside[close..].starts_with('{') {
            return Err(unpaired());
        }
        nth += 1;
        let field = &inside[..close];
        let piece = match field.split_once(':') {
            None if field == "session_digest" => Some(Piece::Digest),
            None => Field::of(field).map(Piece::Field),
            Some((kind, name)) => Reference::of(kind, name).map(Piece::Reference),
        }
        .ok_or_else(|| format!("placeholder {nth} is not one of {KNOWN}"))?;
        if open > 0 {
            pieces.push(Piece::Text(&rest[..open]));
        }
        pieces.push(piece);
        rest = &inside[close + 1..];
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest));
    }
    Ok(pieces)
}

/// 模板 `template` 写得对不对：括号配对，括号里只有 `{session_digest}`、`{model}`、`{context_window}`、`{max_output}`、
/// `{secret:<名字>}`（名字照 [`miyu_config::secret::valid_name`]）、`{env:<变量>}`。不对的交回原话，原话不带模板里的任何一段（施工 PH-1）。
///
/// # Errors
///
/// 写了别的占位、括号没配对。
pub fn check(template: &str) -> Result<(), String> {
    pieces(template).map(|_| ())
}

/// 模板 `template` 里引用的密钥、环境变量，照先后（施工 PH-1 补：和 `key` 一样进 `secret.list` 的 `used_by`、取不到的报警告，
/// [`crate::header_refs`]）。写得不对的模板没有：读配置时已经报过。
pub fn references(template: &str) -> Vec<Reference> {
    pieces(template)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Reference(reference) => Some(reference),
            Piece::Text(_) | Piece::Digest | Piece::Field(_) => None,
        })
        .collect()
}

/// 照种子 `seed` 换好模板 `template`：`{session_digest}` 照种子算，`{secret:…}`、`{env:…}` 照 `secret` 取（和 `key` 同一个取法，
/// 施工 PH-1）；`{model}` 这几格留着，真发的那一刻照这一次请求填（施工 PH-3，[`Filled::finish`]）。模板读配置、读档案时
/// 已经查过（[`check`]）；查不过的不该走到这里，照原样交回。
///
/// 用到请求那几格的头也照样取密钥：取不到的照旧报，不看这一次发不发它（施工 PH-3）。
///
/// # Errors
///
/// 引用的密钥、环境变量取不到：交回那个引用，不交半截的值。
pub fn fill(
    template: &str,
    seed: &str,
    secret: &dyn Fn(&Reference) -> Option<Secret>,
) -> Result<Filled, Reference> {
    let Ok(pieces) = pieces(template) else {
        return Ok(Filled(vec![Part::Text(template.to_string())]));
    };
    let mut parts = Vec::new();
    let mut text = String::with_capacity(template.len());
    for piece in pieces {
        match piece {
            Piece::Text(written) => text.push_str(written),
            Piece::Digest => text.push_str(&digest(seed)),
            Piece::Reference(reference) => match secret(&reference) {
                Some(value) => text.push_str(value.expose()),
                None => return Err(reference),
            },
            Piece::Field(field) => {
                parts.push(Part::Text(std::mem::take(&mut text)));
                parts.push(Part::Field(field));
            }
        }
    }
    parts.push(Part::Text(text));
    Ok(Filled(parts))
}

#[cfg(test)]
mod tests;
