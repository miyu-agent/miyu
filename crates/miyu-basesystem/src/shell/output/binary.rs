//! 留下的输出是不是二进制（施工 SH-4，`internal/blueprint/tools/shell.md`「怎么走」第 9 条）：是的，交给她的不是那些字节，
//! 是一句 `binary.txt`。原来照 UTF-8 有损解，`cat x.png` 这类最多三万个乱码字进上下文，之后每个请求都要重读。
//!
//! 只看内存里留下的头尾。「坏字节」是 NUL、照 UTF-8 解不开的字节、除 `\t \n \r \x08 \x0c \x1b` 以外的 C0 控制字符、`\x7f`；
//! 坏字节不少于 [`FEWEST`] 个、并且占留下的字节的十分之一以上才算（主会话 2026-12-17 定）。`find -print0` 那种每几十个字节
//! 一个 NUL 的、带颜色的、带 `\r` 和退格的进度条、夹着零星几个 latin-1 字节的文本都远不到十分之一。
//!
//! UTF-16 的不算（Windows 上 `wsl -l` 这类命令照 UTF-16 写）：开头是 BOM 的，或者前 [`WINDOW`] 个字节里 NUL 差不多都落在
//! 同一边（奇数位或者偶数位）、那一边至少四分之一是 NUL 的。两个比例（四分之三、四分之一）是施工时定的技术细节：ELF 这类的 NUL
//! 两边都有，`bytes(range(256))` 这类的 NUL 只在一边却很稀。

/// 坏字节至少这么多个才算二进制：很短的输出里几个怪字节不值得换成一句话。
const FEWEST: usize = 32;

/// 看 UTF-16 的样子只看开头这么多字节。
const WINDOW: usize = 4096;

/// `bytes` 是不是二进制（模块开头的规则）。
pub(super) fn binary(bytes: &[u8]) -> bool {
    if utf16(bytes) {
        return false;
    }
    let bad = bad(bytes);
    bad >= FEWEST && bad * 10 >= bytes.len()
}

/// 坏字节有几个。
fn bad(bytes: &[u8]) -> usize {
    bytes
        .utf8_chunks()
        .map(|chunk| {
            let controls = chunk.valid().bytes().filter(|&byte| control(byte)).count();
            controls + chunk.invalid().len()
        })
        .sum()
}

/// 不算正常文本的控制字符：NUL、除 `\t \n \r \x08 \x0c \x1b` 以外的 C0、`\x7f`。
fn control(byte: u8) -> bool {
    match byte {
        b'\t' | b'\n' | b'\r' | 0x08 | 0x0c | 0x1b => false,
        0x00..=0x1f | 0x7f => true,
        _ => false,
    }
}

/// 像 UTF-16：开头是 BOM（`FF FE`、`FE FF`），或者前 [`WINDOW`] 个字节里 NUL 至少四分之三落在同一边、那一边至少四分之一是 NUL。
fn utf16(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return true;
    }
    let window = &bytes[..bytes.len().min(WINDOW)];
    let nuls = |side: usize| {
        window
            .iter()
            .skip(side)
            .step_by(2)
            .filter(|&&byte| byte == 0)
            .count()
    };
    let (even, odd) = (nuls(0), nuls(1));
    let more = even.max(odd);
    let slots = window.len() / 2;
    more > 0 && more * 4 >= (even + odd) * 3 && more * 4 >= slots
}

#[cfg(test)]
mod tests;
