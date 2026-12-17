use std::io::Cursor;

use super::*;

fn page(text: &str, offset: u64) -> Page {
    Page::read(Box::new(Cursor::new(text.to_string())), offset)
}

#[test]
fn lines_are_counted_with_or_without_the_last_newline() {
    assert_eq!(page("", 1), Page::default());
    let with = page("a\nb\n", 1);
    let without = page("a\nb", 1);
    assert_eq!((with.total, with.lines), (2, Some((1, 2))));
    assert_eq!(with, without, "最后一段没有换行的也算一行");
    assert_eq!(page("\n\n", 1).text, "\n\n", "空行照样算");
}

#[test]
fn the_page_stops_on_a_whole_line_and_keeps_counting() {
    let line = "x".repeat(LIMIT / 2);
    let text = format!("{line}\n{line}\ny\nz\n");
    let first = page(&text, 1);
    assert_eq!(first.lines, Some((1, 2)), "正好到上限的那一行照给");
    assert_eq!(first.total, 4, "停了照样数到结尾");
    let rest = page(&text, 3);
    assert_eq!((rest.text.as_str(), rest.lines), ("y\nz\n", Some((3, 4))));
    let over = page(&format!("{line}\n{line}x\n"), 1);
    assert_eq!(over.lines, Some((1, 1)), "多一个字就停在前一行");
}

#[test]
fn one_line_longer_than_the_page_is_cut() {
    let long = "字".repeat(LIMIT + 5);
    let got = page(&format!("{long}\nnext\n"), 1);
    assert_eq!(got.lines, Some((1, 1)));
    assert_eq!(got.text, format!("{}…\n", "字".repeat(LIMIT)));
    assert_eq!(page(&format!("{long}\nnext\n"), 2).text, "next\n");
}

#[test]
fn an_offset_past_the_end_has_no_lines() {
    let got = page("a\nb\n", 3);
    assert_eq!((got.lines, got.total, got.text.as_str()), (None, 2, ""));
}

#[test]
fn a_line_exactly_as_long_as_the_page_is_whole() {
    let line = "字".repeat(LIMIT);
    let got = page(&format!("{line}\nnext\n"), 1);
    assert_eq!(got.text, format!("{line}\n"), "正好到上限的不截、不补 `…`");
    assert_eq!(got.lines, Some((1, 1)));
}

/// 照一个简单的线性同余造 `len` 个看着随机的字节，再照 `shell/background.rs` 那样有损解成字。
fn garbage(seed: u32, len: usize) -> String {
    let mut state = seed;
    let bytes: Vec<u8> = (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// 照 `binary.txt` 的样子说一截多大。
fn say(bytes: u64) -> String {
    format!("Binary output, {bytes} bytes, not shown.\n")
}

#[test]
fn text_is_left_byte_for_byte() {
    for text in [
        "\x1b[1;32mok\x1b[0m\tcompiled\r[###  ] 50%\n".repeat(100),
        "编译完成 🎉\n\n第二行\n".repeat(100),
        "no newline at the end".to_string(),
        String::new(),
    ] {
        assert_eq!(hide(&text, say), text);
    }
}

#[test]
fn a_binary_run_becomes_one_line() {
    let zeros = "\0".repeat(2000);
    assert_eq!(hide(&zeros, say), say(2000), "全是 NUL 的");
    let blob = garbage(7, 3000);
    let shown = hide(&format!("{blob}\n"), say);
    assert!(
        shown.starts_with("Binary output, ") && !shown.contains('\u{FFFD}'),
        "{shown:?}"
    );
}

#[test]
fn text_around_a_binary_run_is_kept() {
    let text = format!("before\n\n{}\n\nafter\n", "\0".repeat(500));
    assert_eq!(
        hide(&text, say),
        format!("before\n\n{}after\n", say(500)),
        "夹在里面的空行算进那一截"
    );
}

#[test]
fn a_few_stray_characters_are_kept() {
    let text = "caf\u{FFFD}\n".repeat(20);
    assert_eq!(hide(&text, say), text, "不到 32 个");
    let utf16: String = "Ubuntu (Default)\r\nDebian\r\n"
        .repeat(30)
        .chars()
        .flat_map(|c| [c, '\0'])
        .collect();
    assert_eq!(hide(&utf16, say), utf16, "UTF-16 读成字节的照旧");
}
