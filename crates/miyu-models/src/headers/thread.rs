//! Responses 会话标识（施工 RCA-2，`internal/blueprint/drivers/openai-responses.md`「缓存」）：照种子确定地算一个 UUIDv7 文本，
//! 填进请求体的 `prompt_cache_key` 和请求头 `session-id`、`thread-id`。
//!
//! 种子和 `{session_digest}` 是同一个（会话编号，分叉出来的照来源会话，施工 FC-1），所以重启以后不变，分叉沿用来源会话的
//! 标识，前缀一样的请求上游认同一个标识。不存文件、不碰磁盘。形状照参考客户端（Codex）发的 UUIDv7，上游最不容易挑剔；
//! 随机的那几位换成种子加前缀的 SHA-256，不把本机的会话编号原样发出去。

use sha2::{Digest, Sha256};

use super::{FIXED_MS, uuid_v7_ms};

/// 算标识时种子前面加的这一截：同一个种子在别处算的哈希（`{session_digest}`）和它不相干。
const PREFIX: &str = "responses-thread:";

/// 种子 `seed` 的 Responses 会话标识：36 个字符的小写 UUIDv7 文本。
///
/// 前 48 位是种子自己的毫秒数（种子是 UUIDv7 时取它记的，不是的照 [`FIXED_MS`]），其余照 `SHA-256("responses-thread:" + 种子)`
/// 的前 10 个字节填，再设版本 7 和 RFC 4122 变体位。同一个种子永远同一个值。
pub fn responses_thread(seed: &str) -> String {
    let ms = uuid_v7_ms(seed).unwrap_or(FIXED_MS);
    let hash = Sha256::digest(format!("{PREFIX}{seed}").as_bytes());
    let mut bytes = [0u8; 16];
    bytes[..6].copy_from_slice(&ms.to_be_bytes()[2..]);
    bytes[6..].copy_from_slice(&hash[..10]);
    bytes[6] = 0x70 | (bytes[6] & 0x0F);
    bytes[8] = 0x80 | (bytes[8] & 0x3F);
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}
