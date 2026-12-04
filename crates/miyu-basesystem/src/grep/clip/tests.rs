use std::io::Read;

use super::{Clip, clipped};

/// 一次只交 `step` 个字节的读法：截的地方落在两次读之间也要对。
struct Trickle<'a> {
    rest: &'a [u8],
    step: usize,
}

impl Read for Trickle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.step.min(buf.len()).min(self.rest.len());
        buf[..n].copy_from_slice(&self.rest[..n]);
        self.rest = &self.rest[n..];
        Ok(n)
    }
}

fn through(input: &[u8], most: usize, step: usize) -> Vec<u8> {
    let mut out = Vec::new();
    Clip::new(Trickle { rest: input, step }, most)
        .read_to_end(&mut out)
        .expect("读得了");
    out
}

#[test]
fn a_long_line_keeps_its_head_and_its_newline_short_ones_pass_as_they_are() {
    let input = b"abcdefgh\nxy\n0123456789\nlast";
    for step in [1, 2, 3, 5, 64] {
        assert_eq!(
            through(input, 4, step),
            b"abcd\nxy\n0123\nlast",
            "一次读 {step} 个字节"
        );
    }
    assert_eq!(through(input, 100, 7), input);
}

#[test]
fn line_numbers_stay_since_every_newline_is_kept() {
    let mut input = vec![b'a'; 10_000];
    input.extend_from_slice(b"\nb\n\n");
    input.extend(std::iter::repeat_n(b'c', 5000));
    let out = through(&input, 8, 4096);
    assert_eq!(out, b"aaaaaaaa\nb\n\ncccccccc");
}

#[test]
fn a_nul_in_the_dropped_tail_still_marks_it_binary() {
    let mut input = vec![b'a'; 100];
    input.push(0);
    input.extend_from_slice(b"zz\nok\n");
    let out = through(&input, 10, 16);
    assert_eq!(&out[..10], b"aaaaaaaaaa");
    assert_eq!(&out[10..], b"\0\nok\n");
}

#[test]
fn utf16_is_decoded_before_it_is_clipped() {
    // 带 BOM 的 UTF-16 大端：截在解出来的 UTF-8 上，后面那一行照样对得上。
    let mut input = vec![0xFE, 0xFF];
    for unit in "一二三四五六\nok\n".encode_utf16() {
        input.extend_from_slice(&unit.to_be_bytes());
    }
    let mut out = Vec::new();
    clipped(input.as_slice(), 7)
        .read_to_end(&mut out)
        .expect("读得了");
    // 7 个字节：两个整字加半个字，搜的时候半个字照替换符算。
    assert_eq!(&out[..6], "一二".as_bytes());
    assert!(out.ends_with(b"\nok\n"), "{out:?}");
}
