//! 核心的版本和它记在 `run/version` 里的那一份（施工 HO-1，`internal/blueprint/ipc.md`「`run/` 里有什么」）：核心在
//! [`crate::Listener::publish`] 写 `run/socket` 之前写它，头连核心之前照 [`published`] 读，一眼认出在跑的核心是不是比自己旧；
//! 这一版以前的核心不写，见 [`Published::Unknown`]。

use std::borrow::Cow;

use miyu_store::root::DataRoot;

use crate::files;

/// 这个核心的版本：握手回应的 `core.version`、`run/version` 都照它写。
///
/// 发出去的程序是编译时的版本号。打开 `testkit` 的构建（`cargo test` 编出来的主程序）另认测试口子 `MIYU_TEST_CORE_VERSION`：
/// 测试照它起一个「旧版」「新版」的核心，看新版的头接不接管它。
pub fn core_version() -> Cow<'static, str> {
    #[cfg(any(test, feature = "testkit"))]
    if let Ok(version) = std::env::var("MIYU_TEST_CORE_VERSION") {
        return Cow::Owned(version);
    }
    Cow::Borrowed(env!("CARGO_PKG_VERSION"))
}

/// `run/` 里看得出的、在接连接的核心是哪一版。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Published {
    /// 没有 `run/socket`：没有核心在接连接（没在跑、正在起来、正在收尾）。
    Nothing,
    /// 有 `run/socket`，`run/version` 写的是这一版。
    Version(String),
    /// 有 `run/socket`，`run/version` 没有或者读不出：多半是这一版以前的核心，要握手才知道。
    Unknown,
}

/// 读 `run/` 里记下的位置和版本：常走的路只多读一个小文件，不连核心。
pub fn published(root: &DataRoot) -> Published {
    if !files::has_location(root) {
        return Published::Nothing;
    }
    match files::read_version(root) {
        Some(version) => Published::Version(version),
        None => Published::Unknown,
    }
}

#[cfg(test)]
mod tests;
