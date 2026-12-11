//! 动图、视频照文件头认（施工 P-19）。

use super::{animated, video};
use crate::picture::samples::{ebml, gif, mp4, png, webp};

#[test]
fn gifs_with_two_frames_and_animated_webp_and_apng_move() {
    assert!(animated(&gif(10, 10, 2, 0)));
    assert!(animated(&gif(10, 10, 3, 600)), "跳得过注释");
    assert!(animated(&webp(10, 10, true)));
    assert!(animated(&png(10, 10, true)));
}

#[test]
fn still_pictures_and_broken_ones_do_not_move() {
    assert!(!animated(&gif(10, 10, 1, 0)), "一帧的 GIF");
    assert!(!animated(&webp(10, 10, false)));
    assert!(!animated(&png(10, 10, false)));
    assert!(!animated(&[0xFF, 0xD8, 0xFF, 0xE0]));
    let cut = gif(10, 10, 2, 0);
    assert!(!animated(&cut[..cut.len() - 12]), "截在第二帧以前的");
    assert!(!animated(b"hello"));
}

#[test]
fn mp4_and_webm_are_known_by_their_heads() {
    assert_eq!(video(&mp4(0)), Some("video/mp4"));
    assert_eq!(video(&ebml("webm", 0)), Some("video/webm"));
    assert_eq!(video(&ebml("matroska", 0)), None, "MKV 不算");
    assert_eq!(video(&mp4(0)[..7]), None, "截断的");
    assert_eq!(
        video(b"\x00\x00\x00\x18ftyp"[..].as_ref()),
        Some("video/mp4")
    );
    assert_eq!(video(&gif(10, 10, 2, 0)), None);
    assert_eq!(video(b""), None);
}
