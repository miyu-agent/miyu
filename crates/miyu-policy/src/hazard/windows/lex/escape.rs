//! 双引号里反引号的特殊字（施工 SEC-8，PowerShell 的 about_Special_Characters）：`` `0 `` 是 NUL，`` `a `` `` `b `` `` `e ``
//! `` `f `` `` `n `` `` `r `` `` `t `` `` `v `` 是控制字，`` `u{XXXX} ``（一到六位十六进制，PowerShell 6 起）是那个码点。照它们解成
//! 字再判：`` "C:`u{5c}" `` 就是 `C:\`。别的反引号只让下一个字照原样（`lex.rs` 的 `escaped`）；`` `u{ `` 写坏的、码点不是字的
//! 也照原样读，不当说不清放过。NUL 记在字里，判路径时截在那里再判一次（`paths::readings`）。

/// `chars` 里 `at`（反引号后面）起是不是特殊字：是的交回解出来的字，`at` 挪过它；不是的交回空的、`at` 不动。
pub(super) fn special(chars: &[char], at: &mut usize) -> Option<char> {
    let decoded = match chars.get(*at)? {
        '0' => '\0',
        'a' => '\x07',
        'b' => '\x08',
        'e' => '\x1b',
        'f' => '\x0c',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'v' => '\x0b',
        'u' => return unicode(chars, at),
        _ => return None,
    };
    *at += 1;
    Some(decoded)
}

/// `` `u{XXXX} ``：一到六位十六进制、配上收尾的 `}`、是个字的才算。
fn unicode(chars: &[char], at: &mut usize) -> Option<char> {
    if chars.get(*at + 1) != Some(&'{') {
        return None;
    }
    let digits: String = chars
        .get(*at + 2..)?
        .iter()
        .take_while(|c| c.is_ascii_hexdigit())
        .collect();
    let end = *at + 2 + digits.len();
    if digits.is_empty() || digits.len() > 6 || chars.get(end) != Some(&'}') {
        return None;
    }
    let decoded = char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?;
    *at = end + 1;
    Some(decoded)
}
