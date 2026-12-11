//! 手写的另配的请求头（`providers.<id>.headers`）：读配置时并进档案 `headers` 那一份（`provider.rs` 的 `provider`）。
//!
//! 每一条写成 `名字: 值`：名字照 HTTP 头的写法（RFC 9110 的 token），值是模板（[`crate::headers`]），令牌写成
//! `{secret:…}`、`{env:…}`，发的时候才换成真值（施工 PH-1，[`Provider::headers`]）。同名的（不分大小写）盖过档案里的，不两条
//! 一起发。只在配置文件里写，设置页不画（`settings.rs` 的 `hidden`）。

use std::collections::BTreeMap;

use miyu_config::secret::{Reference, Secret};

use super::{NoModel, Provider};
use crate::headers;

/// 另配的头里引用的密钥、环境变量取不到（施工 PH-1）：哪一家、哪个头、引用的什么。不带值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfilled {
    /// 供应商的编号。
    pub provider: String,
    /// 头的名字。
    pub header: String,
    /// 取不到的引用。
    pub reference: Reference,
}

impl From<Unfilled> for NoModel {
    /// 原话：`provider "<编号>" header "<名字>" has no usable {secret:<名字>}`，照 key 取不到的说法。
    fn from(unfilled: Unfilled) -> NoModel {
        let (kind, name) = unfilled.reference.parts();
        NoModel(format!(
            "provider {:?} header {:?} has no usable {{{kind}:{name}}}",
            unfilled.provider, unfilled.header
        ))
    }
}

impl Provider {
    /// 另配的头，照知道的那一次请求 `context` 换好模板（施工 8-14，[`crate::headers`]）：会话的是会话编号，一次性的是用途，
    /// `provider.test` 是 [`headers::PROBE_SEED`]；`{model}`、`{context_window}`、`{max_output}` 照这一次发给的模型（施工 PH-3）。
    /// `{secret:…}`、`{env:…}` 照 `secret` 取，和 key 同一个取法（施工 PH-1）。照名字排。
    ///
    /// # Errors
    ///
    /// 有一个头引用的密钥、环境变量取不到：交回第一个（[`Unfilled`]），这一家这一次发不了。
    pub fn headers(
        &self,
        context: &headers::Context<'_>,
        secret: &dyn Fn(&Reference) -> Option<Secret>,
    ) -> Result<Vec<(String, String)>, Unfilled> {
        self.headers
            .iter()
            .map(|(name, template)| {
                headers::fill(template, context, secret)
                    .map(|value| (name.clone(), value))
                    .map_err(|reference| Unfilled {
                        provider: self.id.clone(),
                        header: name.clone(),
                        reference,
                    })
            })
            .collect()
    }
}

/// 手写的另配的头（`providers.<id>.headers`）：档案的那一份，盖上这里的。每一条写成 `名字: 值`，名字照 HTTP 头的
/// 写法（RFC 9110 的 token），值是模板（[`crate::headers`]）。同名的（不分大小写）盖过档案里那一份，不两条一起发。
///
/// 只在配置文件里写，设置页不画（`settings.rs` 的 `hidden`）。
///
/// # Errors
///
/// 有一条不是 `名字: 值`、名字不是 HTTP 头的名字、是不许写的头（[`headers::RESERVED`]）、值里有控制字符或者写了认不出的
/// 模板。报错只带供应商和头名，不带值。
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
        if headers::RESERVED
            .iter()
            .any(|reserved| reserved.eq_ignore_ascii_case(name))
        {
            return Err(NoModel(format!(
                "provider {id:?}: header {name:?} is set by Miyu and cannot be written"
            )));
        }
        let value = value.trim();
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
