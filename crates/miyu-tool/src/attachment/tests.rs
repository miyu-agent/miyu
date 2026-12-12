use crate::picture::{MAX_BYTES, STORED_SIDE};
use miyu_kernel::id::MediaType;

use super::{Kind, TooBig, kind};

/// 一张 `width` × `height` 的 PNG：签名和 IHDR 就够量宽高；`pad` 个字节接在后面，凑大小。
fn png(width: u32, height: u32, pad: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes.resize(bytes.len() + pad, 0);
    bytes
}

fn media(text: &str) -> MediaType {
    MediaType::parse(text).unwrap()
}

fn file(media_type: &str) -> Result<Kind, TooBig> {
    Ok(Kind::File {
        media_type: media(media_type),
    })
}

#[test]
fn a_measurable_picture_is_an_image_whatever_the_head_says() {
    let image = Ok(Kind::Image {
        media_type: media("image/png"),
        width: 800,
        height: 600,
    });
    assert_eq!(kind(&png(800, 600, 0), None), image);
    assert_eq!(
        kind(&png(800, 600, 0), Some(media("image/jpeg"))),
        image,
        "头写的不算"
    );
    // 开头像 PNG、量不出宽高的，当文件。
    assert_eq!(
        kind(b"\x89PNG\r\n\x1a\n\x00\x00", None),
        file("application/octet-stream")
    );
}

#[test]
fn pictures_over_the_limits_are_too_big_and_the_limits_themselves_fit() {
    // 再认一遍照存着的上限（施工 IMG-1）：以前收下的 8000 照认。
    assert!(kind(&png(STORED_SIDE, STORED_SIDE, 0), None).is_ok());
    assert_eq!(kind(&png(STORED_SIDE + 1, 10, 0), None), Err(TooBig));
    assert_eq!(kind(&png(10, STORED_SIDE + 1, 0), None), Err(TooBig));
    let header = png(1, 1, 0).len();
    let exact = MAX_BYTES as usize - header;
    assert!(kind(&png(1, 1, exact), None).is_ok(), "正好 5 MiB 的收");
    assert_eq!(kind(&png(1, 1, exact + 1), None), Err(TooBig));
}

#[test]
fn a_pdf_is_known_by_its_first_bytes() {
    let pdf = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n";
    assert_eq!(kind(pdf, None), file("application/pdf"));
    assert_eq!(
        kind(pdf, Some(media("application/octet-stream"))),
        file("application/pdf"),
        "头写的不算"
    );
}

#[test]
fn other_files_take_what_the_head_said_unless_it_claims_pdf_or_image() {
    assert_eq!(
        kind(b"a,b\n1,2\n", Some(media("text/csv"))),
        file("text/csv")
    );
    assert_eq!(kind(b"a,b\n", None), file("text/plain"), "文本");
    assert_eq!(kind(b"", None), file("text/plain"), "空的也是文本");
    assert_eq!(
        kind(b"\x00\x01", None),
        file("application/octet-stream"),
        "二进制"
    );
    assert_eq!(
        kind(b"caf\xE9", None),
        file("application/octet-stream"),
        "不是 UTF-8"
    );
    // 内容不是 PDF、不是图，头却写成了的，照内容认的写。
    assert_eq!(
        kind(b"hello", Some(media("application/pdf"))),
        file("text/plain")
    );
    assert_eq!(
        kind(b"\x00", Some(media("image/png"))),
        file("application/octet-stream")
    );
}

/// 一张真的 `width` × `height` 的 PNG（不透明）。
fn real_png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(width, height, image::Rgb([30, 60, 90]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

/// 进会话照给模型的上限（施工 IMG-1）：3000×3000 的缩到 2000×2000、记下原来多大；1500 的一个字节不动；只有文件头、缩不了的
/// 照存着的上限原样收（以前收下的不拒）。存（`fit`）照存着的上限，3000 的原样存：人格的背景图也经它存。
#[test]
fn a_picture_over_two_thousand_is_shrunk_when_it_goes_into_a_session() {
    let big = real_png(3000, 3000);
    let fitted = super::fit_sent(big.clone(), None).unwrap();
    assert_eq!(
        fitted.kind,
        Kind::Image {
            media_type: media("image/jpeg"),
            width: 2000,
            height: 2000,
        }
    );
    assert_eq!(fitted.shrunk_from, Some((3000, 3000)));
    let stored = super::fit(big.clone(), None).unwrap();
    assert_eq!(stored.bytes, big, "存的时候不缩");
    let small = real_png(1500, 1500);
    let fitted = super::fit_sent(small.clone(), None).unwrap();
    assert_eq!(fitted.bytes, small, "一个字节不动");
    assert_eq!(fitted.shrunk_from, None);
    let broken = png(3000, 10, 0);
    let fitted = super::fit_sent(broken.clone(), None).unwrap();
    assert_eq!(fitted.bytes, broken, "缩不了的照原样");
    assert_eq!(super::fit_sent(png(8001, 10, 0), None), Err(TooBig));
}

/// 动图存的时候不缩（施工 P-19）：缩了只剩第一帧。100 MiB（背景的上限，施工 P-20）以内、每边不超过 8000 的原样收；静态图照旧 5 MiB。进会话
/// 照旧缩到给模型的上限。
#[test]
fn an_animated_picture_over_five_mib_is_kept_as_it_is() {
    use super::{BACKGROUND_LIMIT, fit};
    use crate::picture::samples::gif;
    let moving = gif(640, 360, 2, 6 * 1024 * 1024);
    let kept = fit(moving.clone(), None).expect("收");
    assert_eq!(kept.bytes, moving, "原样存");
    assert_eq!(kept.shrunk_from, None);
    assert!(matches!(
        kept.kind,
        Kind::Image {
            width: 640,
            height: 360,
            ..
        }
    ));
    let still = gif(640, 360, 1, 6 * 1024 * 1024);
    assert_eq!(kind(&still, None), Err(TooBig), "一帧的照静态图的上限");
    let over = gif(640, 360, 2, usize::try_from(BACKGROUND_LIMIT).unwrap());
    assert_eq!(
        kind(&over, None),
        Err(TooBig),
        "过了背景的上限（施工 P-20）"
    );
    assert_eq!(kind(&gif(8001, 10, 2, 0), None), Err(TooBig));
}
