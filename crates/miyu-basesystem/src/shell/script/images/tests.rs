//! 交图的目录（施工 X-35）：建在缓存目录旁边、真实路径、Unix 上只给自己；两次建的不一样；丢掉就删。读一张图：超了每边 2000
//! 的缩，不超的一个字节不动（施工 IMG-1）。

use super::{Folder, read};

#[test]
fn a_folder_is_private_real_and_removed_when_dropped() {
    let temp = std::env::temp_dir().join(format!("miyu-images-test-{}", std::process::id()));
    let cache = temp.join("tool");
    std::fs::create_dir_all(&cache).expect("建得了");
    let one = Folder::create(&cache).expect("建得成");
    let two = Folder::create(&cache).expect("建得成");
    assert_ne!(one.path(), two.path(), "每次一个新的");
    assert_eq!(
        one.path().canonicalize().expect("在"),
        one.path(),
        "交出去的是真实路径"
    );
    assert_eq!(
        one.path().parent(),
        temp.canonicalize().ok().as_deref(),
        "在缓存目录旁边"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(one.path())
            .expect("在")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700, "只给自己");
    }
    let path = one.path().to_path_buf();
    std::fs::write(path.join("a.png"), b"x").expect("写得进");
    drop(one);
    assert!(!path.exists(), "丢掉就删，连里面的");
    drop(two);
    drop(std::fs::remove_dir_all(&temp));
}

/// 一张真的 `side` × `side` 的 PNG。
fn real_square(side: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        side,
        side,
        image::Rgb([1, 2, 3]),
    ))
    .write_to(&mut out, image::ImageFormat::Png)
    .expect("编得了");
    out.into_inner()
}

/// 脚本交的图（施工 IMG-1）：3000×3000 的缩到 2000×2000，1500×1500 的原样交，一个字节不动。
#[test]
fn a_script_image_over_two_thousand_is_shrunk_and_a_smaller_one_untouched() {
    let temp = std::env::temp_dir().join(format!("miyu-images-side-{}", std::process::id()));
    std::fs::create_dir_all(&temp).expect("建得了");
    // 交图照真实的位置打开、路上不跟链接：macOS 的临时目录在链接下面（`/var` → `/private/var`）。
    let temp = temp.canonicalize().expect("在");
    let big = temp.join("big.png");
    std::fs::write(&big, real_square(3000)).expect("写得进");
    let picture = read(&big).expect("交得了");
    assert_eq!((picture.width, picture.height), (2000, 2000));
    let small = real_square(1500);
    let path = temp.join("small.png");
    std::fs::write(&path, &small).expect("写得进");
    let picture = read(&path).expect("交得了");
    assert_eq!(picture.bytes, small, "一个字节不动");
    drop(std::fs::remove_dir_all(&temp));
}
