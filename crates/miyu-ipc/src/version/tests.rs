use super::*;
use crate::test_support::Scratch;
use crate::{Dirs, Lock, open_locked};

/// 发出去的程序报编译时的版本号（这个 crate 的测试不设 `MIYU_TEST_CORE_VERSION`）。
#[test]
fn the_core_reports_the_version_it_was_built_as() {
    assert_eq!(core_version(), env!("CARGO_PKG_VERSION"));
}

/// 核心开始接连接时，`run/version` 和 `run/socket` 一起出现；不再接连接时一起删掉。没有 `run/version` 的（这一版以前的核心）
/// 是「要握手才知道」。
#[tokio::test]
async fn the_version_is_published_with_the_socket_and_forgotten_with_it() {
    let scratch = Scratch::new();
    let root = scratch.root();
    assert_eq!(published(&root), Published::Nothing);
    let opened = open_locked(
        &root,
        &Dirs::current(),
        Lock::acquire(&root).expect("拿得到锁"),
    )
    .expect("开得了");
    assert_eq!(published(&root), Published::Nothing, "开始接连接以前不写");
    opened.listener.publish().expect("写得进");
    assert_eq!(
        published(&root),
        Published::Version(env!("CARGO_PKG_VERSION").to_string())
    );
    assert_eq!(
        std::fs::read_to_string(root.run().join("version")).expect("读得到"),
        format!("{}\n", env!("CARGO_PKG_VERSION"))
    );
    std::fs::remove_file(root.run().join("version")).expect("删得掉");
    assert_eq!(published(&root), Published::Unknown, "老核心不写");
    std::fs::write(root.run().join("version"), "\n").expect("写得进");
    assert_eq!(published(&root), Published::Unknown, "空的当没有");
    drop(opened);
    assert_eq!(published(&root), Published::Nothing);
    assert!(!root.run().join("version").exists(), "走的时候删掉");
}
