//! 手写的另配的请求头（`providers.<id>.headers`）：读配置时并进档案 `headers` 那一份（`provider.rs` 的 `provider`）。
//!
//! 每一条写成 `名字: 值`：名字照 HTTP 头的写法（RFC 9110 的 token），值是模板（[`crate::headers`]），令牌写成
//! `{secret:…}`、`{env:…}`，发的时候才换成真值（施工 PH-1，[`Provider::headers`]）；`{model}`、`{context_window}`、
//! `{max_output}` 照这一次请求填，没有值的整条不发（施工 PH-3，[`Headers`]）。同名的（不分大小写）盖过档案里的，不两条
//! 一起发。只在配置文件里写，设置页不画（`settings.rs` 的 `hidden`）。

use std::collections::BTreeMap;

use miyu_config::secret::{Reference, Secret};

use super::{NoModel, Provider};
use crate::headers::{self, Filled};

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

/// 换好的另配的头（[`Provider::headers`]），两份都照名字排。里面有密钥的真值：不打印。
#[derive(Clone, Default)]
pub struct Headers {
    /// 现在就能发的：没用到 `{model}` 这几格的，和以前一个字节不差。
    pub plain: Vec<(String, String)>,
    /// 用到 `{model}`、`{context_window}`、`{max_output}` 的（施工 PH-3）：真发模型请求的那一刻照这一次的值填
    /// （[`Filled::finish`]），有一格没有值的整条不发。不是模型请求的（试一家、查额度、列模型）整份不发。
    pub waiting: Vec<(String, Filled)>,
}

impl std::fmt::Debug for Headers {
    /// 值里可能有密钥：只写名字。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn names<T>(list: &[(String, T)]) -> Vec<&str> {
            list.iter().map(|(name, _)| name.as_str()).collect()
        }
        f.debug_struct("Headers")
            .field("plain", &names(&self.plain))
            .field("waiting", &names(&self.waiting))
            .finish()
    }
}

impl Provider {
    /// 另配的头，照种子 `seed` 换好模板（施工 8-14，[`crate::headers`]）：会话的是会话编号，一次性的是用途，`provider.test`
    /// 是 [`headers::PROBE_SEED`]。`{secret:…}`、`{env:…}` 照 `secret` 取，和 key 同一个取法（施工 PH-1）；用到这一次请求的值
    /// 的分开放（施工 PH-3，[`Headers::waiting`]），它们引用的密钥也照样取。
    ///
    /// # Errors
    ///
    /// 有一个头引用的密钥、环境变量取不到：交回第一个（[`Unfilled`]），这一家这一次发不了。
    pub fn headers(
        &self,
        seed: &str,
        secret: &dyn Fn(&Reference) -> Option<Secret>,
    ) -> Result<Headers, Unfilled> {
        let mut filled = Headers::default();
        for (name, template) in &self.headers {
            let value = headers::fill(template, seed, secret).map_err(|reference| Unfilled {
                provider: self.id.clone(),
                header: name.clone(),
                reference,
            })?;
            match (value.waits(), value.finish(None)) {
                (false, Some(plain)) => filled.plain.push((name.clone(), plain)),
                _ => filled.waiting.push((name.clone(), value)),
            }
        }
        Ok(filled)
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
