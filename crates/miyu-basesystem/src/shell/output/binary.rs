//! 留下的输出是不是二进制（施工 SH-4，`internal/blueprint/tools/shell.md`「怎么走」第 9 条）：是的，交给她的不是那些字节，
//! 是一句 `binary.txt`。原来照 UTF-8 有损解，`cat x.png` 这类最多三万个乱码字进上下文，之后每个请求都要重读。
//!
//! 只看内存里留下的头尾。「坏字节」是 NUL、照 UTF-8 解不开的字节、除 `\t \n \r \x08 \x0c \x1b` 以外的 C0 控制字符、`\x7f`；
//! 坏字节不少于 32 个、并且占留下的字节的十分之一以上才算（主会话 2026-12-17 定）。`find -print0` 那种每几十个字节
//! 一个 NUL 的、带颜色的、带 `\r` 和退格的进度条、夹着零星几个 latin-1 字节的文本都远不到十分之一。
//!
//! UTF-16 的不算（Windows 上 `wsl -l` 这类命令照 UTF-16 写）：开头是 BOM 的，或者前 4096 个字节里 NUL 差不多都落在
//! 同一边（奇数位或者偶数位）、那一边至少四分之一是 NUL 的。两个比例（四分之三、四分之一）是施工时定的技术细节：ELF 这类的 NUL
//! 两边都有，`bytes(range(256))` 这类的 NUL 只在一边却很稀。
//!
//! 规则里的数和「控制字符」「NUL 的样子」住在 [`miyu_tool::binary`]（施工 SH-5 挪过去）：后台命令的输出照解好的字判，用的是同一份。

use miyu_tool::binary::{alternating, control, too_many};

/// `bytes` 是不是二进制（模块开头的规则）。
pub(super) fn binary(bytes: &[u8]) -> bool {
    if utf16(bytes) {
        return false;
    }
    too_many(bad(bytes), bytes.len())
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

/// 像 UTF-16：开头是 BOM（`FF FE`、`FE FF`），或者 NUL 呈隔一个字节一个的样子（[`alternating`]）。
fn utf16(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) || alternating(bytes)
}

#[cfg(test)]
mod tests;
