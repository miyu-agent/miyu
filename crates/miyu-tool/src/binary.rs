//! 什么算二进制的命令输出（施工 SH-4 定规则，施工 SH-5 挪到这里共用，`internal/blueprint/tools/shell.md`「怎么走」第 9 条）：
//! 前台 `shell` 照读到的字节判（`miyu-basesystem` 的 `shell/output/binary.rs`），后台命令的输出写盘前已经照 UTF-8 有损解成了字，
//! `jobs output` 的一页（`jobs/page.rs`）、回报带的最后一段（`miyu-session` 的 `jobs/output.rs`）照解好的字判（[`text`]）。两边是
//! 同一条规矩：「坏」的不少于 [`FEWEST`] 个、并且占十分之一以上（[`too_many`]）；NUL 差不多都落在同一边的是 UTF-16，不算
//! （[`alternating`]）。
//!
//! 照字判时，「坏字」是 U+FFFD（有损解换上的，一个解不开的字节、或者一截解不开的字节换成一个）、NUL、除 `\t \n \r \x08
//! \x0c \x1b` 以外的 C0 控制字符、`\x7f`（[`bad`]）。BOM 照字已经看不出来（`FF FE` 解成了两个 U+FFFD），只认 NUL 的样子。
//! 十分之一照的是原来大约多少字节（[`size`]）：U+FFFD 记一个字节，别的字照 UTF-8 的长度。

/// 坏的至少这么多个才算二进制：很短的输出里几个怪字节不值得换成一句话。
pub const FEWEST: usize = 32;

/// 看 UTF-16 的样子只看开头这么多字节。
pub const WINDOW: usize = 4096;

/// 坏的有 `bad` 个、一共 `size` 个字节，够不够算二进制：不少于 [`FEWEST`] 个，并且坏的数乘 10 不小于 `size`。
#[must_use]
pub fn too_many(bad: usize, size: usize) -> bool {
    bad >= FEWEST && bad * 10 >= size
}

/// 不算正常文本的控制字符：NUL、除 `\t \n \r \x08 \x0c \x1b` 以外的 C0、`\x7f`。
#[must_use]
pub fn control(byte: u8) -> bool {
    match byte {
        b'\t' | b'\n' | b'\r' | 0x08 | 0x0c | 0x1b => false,
        0x00..=0x1f | 0x7f => true,
        _ => false,
    }
}

/// 像 UTF-16 读成了字节：前 [`WINDOW`] 个字节里 NUL 至少四分之三落在同一边（奇数位或者偶数位）、那一边至少四分之一是 NUL。
/// ELF 这类的 NUL 两边都有，`bytes(range(256))` 这类的 NUL 只在一边却很稀，都不算（两个比例是施工 SH-4 定的技术细节）。
#[must_use]
pub fn alternating(bytes: &[u8]) -> bool {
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

/// 解好的字里的一个坏字：U+FFFD，或者 [`control`] 算的控制字符。
#[must_use]
pub fn bad(c: char) -> bool {
    c == char::REPLACEMENT_CHARACTER || (c.is_ascii() && control(c as u8))
}

/// 解好的一段字原来大约多少字节：U+FFFD 记一个，别的照 UTF-8 的长度。
#[must_use]
pub fn size(text: &str) -> u64 {
    text.chars()
        .map(|c| match c {
            char::REPLACEMENT_CHARACTER => 1,
            c => c.len_utf8() as u64,
        })
        .sum()
}

/// 解好的一段字是不是二进制（模块开头的规则）。
#[must_use]
pub fn text(text: &str) -> bool {
    if alternating(text.as_bytes()) {
        return false;
    }
    let bad = text.chars().filter(|&c| bad(c)).count();
    too_many(bad, usize::try_from(size(text)).unwrap_or(usize::MAX))
}

#[cfg(test)]
mod tests;
