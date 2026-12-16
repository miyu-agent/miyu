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

/// 像 PNG：签名、IHDR 块，后面是压缩过的数据。
fn png(len: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\x01\0\0\0\x01\0\x08\x06\0\0\0".to_vec();
    bytes.extend(noise(7, len));
    bytes
}

/// 像 ELF：文件头，后面是大片的 NUL 夹着几段代码和字符串表。
fn elf(len: usize) -> Vec<u8> {
    let mut bytes = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x03\0\x3e\0\x01\0\0\0".to_vec();
    while bytes.len() < len {
        bytes.extend([0; 200]);
        bytes.extend(noise(bytes.len() as u32, 40));
        bytes.extend(b"__libc_start_main\0GLIBC_2.34\0");
    }
    bytes
}

/// 照 UTF-16LE 写 `text`，`bom` 说开头带不带 BOM。
fn utf16le(text: &str, bom: bool) -> Vec<u8> {
    let mut bytes = if bom { vec![0xFF, 0xFE] } else { Vec::new() };
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

#[test]
fn compressed_bytes_are_binary() {
    assert!(binary(&png(4000)));
    let mut gzip = b"\x1f\x8b\x08\0\0\0\0\0\0\x03".to_vec();
    gzip.extend(noise(11, 1000));
    assert!(binary(&gzip));
}

#[test]
fn an_executable_full_of_nuls_is_binary() {
    assert!(binary(&elf(8000)));
    assert!(
        binary(&[0; 2000]),
        "全是 NUL 的也是，两边都有 NUL 不像 UTF-16"
    );
}

#[test]
fn a_few_bad_bytes_are_not_enough() {
    assert!(!binary(&noise(3, 31)), "不到 32 个坏字节");
    let mut text = "plain text line\n".repeat(10).into_bytes();
    text.extend([0; 31]);
    assert!(!binary(&text), "31 个 NUL 不够");
    text.push(0);
    assert!(binary(&text), "32 个、过了十分之一就算");
}

#[test]
fn null_separated_names_are_text() {
    // `find -print0`：每几十个字节一个 NUL。
    let names: Vec<u8> = (0..400)
        .flat_map(|n| format!("./src/module_{n}/some_source_file.rs\0").into_bytes())
        .collect();
    assert!(!binary(&names));
}

#[test]
fn colours_and_progress_bars_are_text() {
    let colours = "\x1b[1;32mok\x1b[0m test \x1b[31mfailed\x1b[0m\n".repeat(200);
    assert!(!binary(colours.as_bytes()));
    let progress = "\r[#####     ] 50%\x08\x08\x08\x0c".repeat(200);
    assert!(!binary(progress.as_bytes()));
}

#[test]
fn text_with_a_few_latin1_bytes_is_text() {
    let mut text = Vec::new();
    for n in 0..200 {
        text.extend(format!("line {n}: caf").as_bytes());
        text.extend(if n % 5 == 0 {
            b"\xe9\n".as_slice()
        } else {
            b"e\n"
        });
    }
    assert!(!binary(&text));
}

#[test]
fn empty_output_is_text() {
    assert!(!binary(b""));
}

#[test]
fn utf16_output_is_left_as_it_is() {
    let listing =
        "Windows Subsystem for Linux Distributions:\r\nUbuntu (Default)\r\nDebian\r\n".repeat(20);
    assert!(!binary(&utf16le(&listing, false)), "隔一个字节一个 NUL");
    assert!(!binary(&utf16le(&listing, true)));
    let mut big_endian = vec![0xFE, 0xFF];
    big_endian.extend(noise(5, 2000));
    assert!(!binary(&big_endian), "开头是 BOM 的不判");
    let mut tail = utf16le(&listing, false);
    tail.extend(noise(9, 20_000));
    assert!(!binary(&tail), "只看前 4096 个字节的样子");
}

#[test]
fn nuls_on_one_side_but_sparse_are_not_utf16() {
    // `bytes(range(256))`：NUL 都在偶数位，256 个字节才一个。
    let ramp: Vec<u8> = (0..8).flat_map(|_| 0..=255u8).collect();
    assert!(binary(&ramp));
}
