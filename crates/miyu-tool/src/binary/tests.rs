//! 照字判（[`text`]）的表，和 SH-4 照字节判的那张（`miyu-basesystem` 的 `shell/output/binary/tests.rs`）对着：同样的字节照
//! 后台命令写盘那样有损解成字以后，判出来一样。

use super::*;

/// 照一个简单的线性同余造 `len` 个看着随机的字节（压缩过的 PNG、gzip 正文就是这样）：同一个种子每次都一样。
fn noise(seed: u32, len: usize) -> Vec<u8> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

/// 照后台命令写盘那样有损解（`shell/background.rs` 的 `Decoder`）。
fn stored(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn compressed_bytes_are_binary() {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\x01\0\0\0\x01\0\x08\x06\0\0\0".to_vec();
    png.extend(noise(7, 4000));
    assert!(text(&stored(&png)));
    assert!(text(&stored(&noise(11, 1000))), "随便的字节");
}

#[test]
fn an_executable_full_of_nuls_is_binary() {
    let mut elf = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x03\0\x3e\0\x01\0\0\0".to_vec();
    while elf.len() < 8000 {
        elf.extend([0; 200]);
        elf.extend(noise(elf.len() as u32, 40));
        elf.extend(b"__libc_start_main\0GLIBC_2.34\0");
    }
    assert!(text(&stored(&elf)));
    assert!(
        text(&stored(&[0; 2000])),
        "全是 NUL 的两边都有 NUL，不像 UTF-16"
    );
    let ramp: Vec<u8> = (0..8).flat_map(|_| 0..=255u8).collect();
    assert!(text(&stored(&ramp)), "NUL 只在一边却很稀");
}

#[test]
fn a_few_bad_characters_are_not_enough() {
    let mut piece = "plain text line\n".repeat(10);
    piece.push_str(&"\u{FFFD}".repeat(31));
    assert!(!text(&piece), "31 个不够");
    piece.push('\u{FFFD}');
    assert!(text(&piece), "32 个、过了十分之一就算");
    let mut latin1 = Vec::new();
    for n in 0..200 {
        latin1.extend(format!("line {n}: caf").as_bytes());
        latin1.extend(if n % 5 == 0 {
            b"\xe9\n".as_slice()
        } else {
            b"e\n"
        });
    }
    assert!(!text(&stored(&latin1)), "夹着零星几个 latin-1 字节");
}

#[test]
fn ordinary_text_is_text() {
    let colours = "\x1b[1;32mok\x1b[0m test \x1b[31mfailed\x1b[0m\n".repeat(200);
    assert!(!text(&colours));
    assert!(!text(&"\r[#####     ] 50%\x08\x08\x08\x0c\t".repeat(200)));
    assert!(
        !text(&"编译完成，耗时 3 秒 🎉\n".repeat(200)),
        "中文、emoji"
    );
    let names: String = (0..400)
        .map(|n| format!("./src/module_{n}/some_source_file.rs\0"))
        .collect();
    assert!(!text(&names), "`find -print0`");
    assert!(!text(""));
}

#[test]
fn utf16_read_as_bytes_is_left_as_it_is() {
    let listing =
        "Windows Subsystem for Linux Distributions:\r\nUbuntu (Default)\r\nDebian\r\n".repeat(20);
    let bytes: Vec<u8> = listing.encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert!(!text(&stored(&bytes)), "隔一个字节一个 NUL");
}

#[test]
fn the_size_counts_a_replacement_as_one_byte() {
    assert_eq!(size("ab\u{FFFD}\n"), 4);
    assert_eq!(size("猫"), 3);
    // 一截解不开的字节（开头对、后面断了的）换成一个 U+FFFD：数出来只少不多，差得不远。
    let guessed = size(&stored(&noise(3, 2000)));
    assert!((1800..=2000).contains(&guessed), "{guessed}");
}
