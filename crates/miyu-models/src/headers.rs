//! 档案里另配的头（`internal/blueprint/models.md`「怎么走」第一条第 4 条、第八条第 1 条，施工 8-14）：值是模板，会话那一格是
//! `{session_digest}`——26 位小写十六进制，照 opencode 的会话编号的样子：前 12 位是种子的时间照 opencode 的倒序编法，
//! 后 14 位是种子的 SHA-256 的十六进制前 14 位（施工 8-14 补：Zen 的免费档查前 12 位，乱码的一律 403）。种子是会话编号（同一个
//! 会话重启以后还是它，UUIDv7 里带着造它的时间），一次性调用是用途，`provider.test` 是固定的 `provider.test`；不是 UUIDv7 的
//! 照一个固定的时间。
//!
//! 施工 PH-1 起还认 `{secret:<名字>}`、`{env:<变量>}`：令牌照 `key` 的写法放进密钥文件、环境变量，配置里、`config.changed` 的
//! 留痕里、`config.get` 交给头的只有占位，发请求的那一刻才换成真值。别的 `{…}` 读配置、读档案时就报错，报错不带值。
//!
//! 施工 PH-3 起认请求级字段：`{model}`（这一次发给哪个模型，照供应商的叫法）、`{context_window}`（这个模型的上下文窗口）、
//! `{max_output}`（这个模型的最大输出）。资料里没有的换成空的。换模板知道几格由 [`Context`] 带着走：挑候选的那一处按真发的
//! 那个模型查资料；试一家、查额度、远程 embedding 不是照会话里的模型发的，只知道种子（[`Context::of_seed`]）。
//!
//! 换好的头由路由挂到端点上（`miyu-session` 的 `route/choice.rs`、`route/probe.rs`），HTTP 执行器照端点另配的头发。

use miyu_config::secret::{Reference, Secret};
use sha2::{Digest, Sha256};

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

/// 换模板时知道的那一次请求（施工 PH-3）：会话种子，和这一次发给哪个模型、它的窗口、最大输出。查询额度、试一家、远程
/// embedding 这些不是照会话里的模型发的，只知道种子（[`Context::of_seed`]），模型那几格换出来是空的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context<'a> {
    /// 会话的种子（会话编号、一次性的用途、`provider.test`）。
    pub seed: &'a str,
    /// 这一次发给哪个模型，照供应商的叫法。
    pub model: &'a str,
    /// 这个模型的上下文窗口；资料里没有的没有。
    pub window: Option<u64>,
    /// 这个模型的最大输出；资料里没有的没有。
    pub max_output: Option<u64>,
}

impl<'a> Context<'a> {
    /// 只知道种子的那几处（施工 PH-3）：`{model}`、`{context_window}`、`{max_output}` 换出来是空的。
    pub fn of_seed(seed: &'a str) -> Context<'a> {
        Context {
            seed,
            model: "",
            window: None,
            max_output: None,
        }
    }
}

/// 模板里的一个请求级字段（施工 PH-3）。
enum Field {
    /// `{session_digest}`。
    Digest,
    /// `{model}`：这一次发给哪个模型。
    Model,
    /// `{context_window}`：这个模型的上下文窗口。
    Window,
    /// `{max_output}`：这个模型的最大输出。
    MaxOutput,
}

impl Field {
    /// 写法认成哪一种；认不出的没有。
    fn of(name: &str) -> Option<Field> {
        match name {
            "session_digest" => Some(Field::Digest),
            "model" => Some(Field::Model),
            "context_window" => Some(Field::Window),
            "max_output" => Some(Field::MaxOutput),
            _ => None,
        }
    }

    /// 照知道的那一次请求 `context` 换好；资料里没有的换成空的（施工 PH-3）。
    fn fill(&self, context: &Context<'_>) -> String {
        match self {
            Field::Digest => digest(context.seed),
            Field::Model => context.model.to_string(),
            Field::Window => context
                .window
                .map(|value| value.to_string())
                .unwrap_or_default(),
            Field::MaxOutput => context
                .max_output
                .map(|value| value.to_string())
                .unwrap_or_default(),
        }
    }
}

/// 模板里的一段：照写的字，或者一个占位。
enum Piece<'a> {
    /// 照写的字。
    Text(&'a str),
    /// 请求级字段（施工 PH-3）。
    Field(Field),
    /// `{secret:<名字>}`、`{env:<变量>}`（施工 PH-1）：发之前照 `key` 的取法换成真值。
    Reference(Reference),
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
/// `{secret:<名字>}`（名字照 [`miyu_config::secret::valid_name`]）、`{env:<变量>}`。不对的交回原话，原话不带模板里的任何
/// 一段（施工 PH-1、PH-3）。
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
            Piece::Text(_) | Piece::Field(_) => None,
        })
        .collect()
}

/// 照知道的那一次请求 `context` 换好模板 `template`：请求级字段照 `context` 算（施工 PH-3），`{secret:…}`、`{env:…}` 照
/// `secret` 取（和 `key` 同一个取法，施工 PH-1）。模板读配置、读档案时已经查过（[`check`]）；查不过的不该走到这里，照原样交回。
///
/// # Errors
///
/// 引用的密钥、环境变量取不到：交回那个引用，不交半截的值。
pub fn fill(
    template: &str,
    context: &Context<'_>,
    secret: &dyn Fn(&Reference) -> Option<Secret>,
) -> Result<String, Reference> {
    let Ok(pieces) = pieces(template) else {
        return Ok(template.to_string());
    };
    let mut filled = String::with_capacity(template.len());
    for piece in pieces {
        match piece {
            Piece::Text(text) => filled.push_str(text),
            Piece::Field(field) => filled.push_str(&field.fill(context)),
            Piece::Reference(reference) => match secret(&reference) {
                Some(value) => filled.push_str(value.expose()),
                None => return Err(reference),
            },
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests;
