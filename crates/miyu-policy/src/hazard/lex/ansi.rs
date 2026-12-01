//! `$'…'`（ANSI-C 引号）里的转义照 bash 解成字（施工 SEC-8，照 LiteMiyu 2026-11-28 的做法）：`rm -rf $'\x2f'` 就是
//! `rm -rf /`。原来记成说不清，说不清的不拦以后就成了真删根。
//!
//! 认的转义：`\a` `\b` `\e` `\E` `\f` `\n` `\r` `\t` `\v` `\\` `\'` `\"` `\?`，`\nnn`（一到三位八进制），`\xHH`（一到两位
//! 十六进制），`\uHHHH`（一到四位）、`\UHHHHHHHH`（一到八位），`\cx`（控制字）。
//!
//! 解不开的照 bash 的结果、照字面判，不当说不清放过（2026-12-01 在 bash 5.3 上实测）：
//! - `\x`、`\u`、`\U` 后面没有数字的，末尾的 `\c`，不认的 `\q` 这类：bash 原样留着反斜杠和那个字，这里也是。
//! - 八进制、`\x` 给的是字节：几个字节合起来照 UTF-8 解，拼不成字的换成 `�`（`/`、`.` 都是单字节，不会被换掉，路径的样子
//!   不变）；`\u` 给的码点不是字的（代理项、过了上限）也换成 `�`。
//! - NUL（`\0`、`\u0000`、`\c@`）：bash 丢掉这一段里后面的，接着读这个词后面的；exec（zsh 也是）把整个参数截在 NUL。这里在字里
//!   记一个 NUL、丢掉这一段后面的，两种读法由判路径的那一步各判一次（`paths.rs` 的 `readings`）。

/// 从 `at`（开头的 `'` 后面）读到收尾的 `'`（读掉它）：交回解好的字。没有收尾的读到结尾。
pub(super) fn decode(chars: &[char], at: &mut usize) -> String {
    let mut bytes: Vec<u8> = Vec::new();
    let mut cut = false;
    while let Some(&c) = chars.get(*at) {
        *at += 1;
        let piece = match c {
            '\'' => break,
            '\\' => escape(chars, at),
            c => Piece::Char(c),
        };
        if cut {
            continue;
        }
        match piece {
            Piece::Char(c) => bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Piece::Byte(0) | Piece::Code(0) => {
                bytes.push(0);
                cut = true;
            }
            Piece::Byte(byte) => bytes.push(byte),
            Piece::Code(code) => {
                let c = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
                bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
            Piece::Literal(c) => {
                bytes.push(b'\\');
                bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
            Piece::Backslash => bytes.push(b'\\'),
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// 一个转义解出来的。
enum Piece {
    /// 一个字。
    Char(char),
    /// 一个字节（八进制、`\x`）。
    Byte(u8),
    /// 一个码点（`\u`、`\U`、`\c`）。
    Code(u32),
    /// bash 原样留着的反斜杠和那个字。
    Literal(char),
    /// 结尾的单个反斜杠。
    Backslash,
}

/// 反斜杠后面的（反斜杠已经读过）。
fn escape(chars: &[char], at: &mut usize) -> Piece {
    let Some(&c) = chars.get(*at) else {
        return Piece::Backslash;
    };
    *at += 1;
    let simple = match c {
        'a' => Some('\x07'),
        'b' => Some('\x08'),
        'e' | 'E' => Some('\x1b'),
        'f' => Some('\x0c'),
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        'v' => Some('\x0b'),
        '\\' | '\'' | '"' | '?' => Some(c),
        _ => None,
    };
    if let Some(simple) = simple {
        return Piece::Char(simple);
    }
    match c {
        '0'..='7' => {
            *at -= 1;
            // 三位八进制最大 0o777：bash 只要低八位。
            let value = digits(chars, at, 8, 3).unwrap_or(0) & 0xff;
            Piece::Byte(u8::try_from(value).unwrap_or(u8::MAX))
        }
        'x' => digits(chars, at, 16, 2).map_or(Piece::Literal(c), |value| {
            Piece::Byte(u8::try_from(value).unwrap_or(u8::MAX))
        }),
        'u' => digits(chars, at, 16, 4).map_or(Piece::Literal(c), Piece::Code),
        'U' => digits(chars, at, 16, 8).map_or(Piece::Literal(c), Piece::Code),
        'c' => match chars.get(*at) {
            Some(&x) if x != '\'' => {
                *at += 1;
                Piece::Code(u32::from(x) & 0x1f)
            }
            _ => Piece::Literal(c),
        },
        _ => Piece::Literal(c),
    }
}

/// 读至多 `most` 位 `radix` 进制的数字；一位都没有的是空的。
fn digits(chars: &[char], at: &mut usize, radix: u32, most: usize) -> Option<u32> {
    let mut value: Option<u32> = None;
    for _ in 0..most {
        let Some(digit) = chars.get(*at).and_then(|c| c.to_digit(radix)) else {
            break;
        };
        *at += 1;
        value = Some(
            value
                .unwrap_or(0)
                .saturating_mul(radix)
                .saturating_add(digit),
        );
    }
    value
}
