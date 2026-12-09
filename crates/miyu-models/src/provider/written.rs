//! 手写的另配的请求头（`providers.<id>.headers`）：读配置时并进档案 `headers` 那一份（`provider.rs` 的 `provider`）。
//!
//! 每一条写成 `名字: 值`：名字照 HTTP 头的写法（RFC 9110 的 token），值是模板、只认 `{session_digest}`（[`crate::headers`]）。
//! 同名的（不分大小写）盖过档案里的，不两条一起发。只在配置文件里写，设置页不画（`settings.rs` 的 `hidden`）。

use std::collections::BTreeMap;

use super::NoModel;
use crate::headers;

/// 手写的另配的头（`providers.<id>.headers`）：档案的那一份，盖上这里的。每一条写成 `名字: 值`，名字照 HTTP 头的
/// 写法（RFC 9110 的 token），值是模板（[`crate::headers`]）。同名的（不分大小写）盖过档案里那一份，不两条一起发。
///
/// 只在配置文件里写，设置页不画（`settings.rs` 的 `hidden`）。
///
/// # Errors
///
/// 有一条不是 `名字: 值`、名字不是 HTTP 头的名字、值里有控制字符或者写了认不出的模板。
pub(super) fn written_headers(
    id: &str,
    written: Option<&[String]>,
    profile: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, NoModel> {
    let mut headers = profile;
    for entry in written.unwrap_or_default() {
        let Some((name, value)) = entry.split_once(':') else {
            // 不把整条写进回话：值里可能就是密钥。
            return Err(NoModel(format!(
                "provider {id:?}: a header is not written as \"name: value\""
            )));
        };
        let name = name.trim();
        if !header_name(name) {
            return Err(NoModel(format!(
                "provider {id:?}: {name:?} is not an HTTP header name"
            )));
        }
        let value = value.trim_start();
        if value.chars().any(char::is_control) {
            return Err(NoModel(format!(
                "provider {id:?}: the value of header {name:?} has a control character"
            )));
        }
        headers::check(value)
            .map_err(|why| NoModel(format!("provider {id:?}: header {name:?}: {why}")))?;
        let same: Vec<String> = headers
            .keys()
            .filter(|other| other.eq_ignore_ascii_case(name))
            .cloned()
            .collect();
        for other in same {
            headers.remove(&other);
        }
        headers.insert(name.to_string(), value.to_string());
    }
    Ok(headers)
}

/// `name` 是 HTTP 头的名字：RFC 9110 的 token（非空）。
fn header_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}
