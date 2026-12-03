//! 缩好的图记在哪（施工 IMG-1）：记了读得回、放在 `scaled-<边长>/<前两位>/<64 位>`；没记过的、边长不一样的、写坏了的是空的；
//! 再记一遍盖掉；记完 `tmp/` 是空的。

use std::fs;

use miyu_kernel::id::{ContentHash, MediaType};

use super::Scaled;
use crate::blob::Blobs;
use crate::test_support::Scratch;

fn scaled(blob: &[u8]) -> Scaled {
    Scaled {
        blob: ContentHash::of(blob),
        media_type: MediaType::parse("image/jpeg").unwrap(),
        width: 2000,
        height: 1500,
    }
}

#[test]
fn what_is_kept_is_read_back_under_its_side() {
    let scratch = Scratch::new();
    let blobs = Blobs::new(scratch.path().join("blobs"));
    let from = ContentHash::of(b"big");
    assert_eq!(blobs.scaled(&from, 2000), None, "没记过");
    blobs.keep_scaled(&from, 2000, &scaled(b"small")).unwrap();
    assert_eq!(blobs.scaled(&from, 2000), Some(scaled(b"small")));
    assert_eq!(blobs.scaled(&from, 1500), None, "边长不一样的不算");
    let hex = from.hex();
    let path = scratch
        .path()
        .join("blobs")
        .join("scaled-2000")
        .join(&hex[..2])
        .join(hex);
    assert!(path.is_file(), "{}", path.display());
    let tmp = scratch.path().join("blobs").join("tmp");
    assert_eq!(fs::read_dir(tmp).unwrap().count(), 0, "临时文件都改了名");
    // 再记一遍盖掉。
    blobs.keep_scaled(&from, 2000, &scaled(b"other")).unwrap();
    assert_eq!(blobs.scaled(&from, 2000), Some(scaled(b"other")));
    // 写坏了的当没记过。
    fs::write(&path, b"{not json").unwrap();
    assert_eq!(blobs.scaled(&from, 2000), None);
}
