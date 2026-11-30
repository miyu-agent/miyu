//! 发版用的几个子命令（施工 RL-9 从 `main.rs` 挪出来：那个文件到了行数上限）。
//!
//! - `dist`：打终端版、零件和桌面版暂存目录（施工 RL-1、RL-8，`dist.rs`）；
//! - `dist-check`：发布前查包（施工 RL-2，`dist/check.rs`）；
//! - `packaging`：照一次发布的 `SHA256SUMS` 填 AUR、Homebrew 的模板（施工 RL-5，`packaging.rs`）；
//! - `linux-packages`：照零件打 deb、rpm，摆好 makepkg 的目录（施工 RL-9，`linux_packages.rs`）；
//! - `install-script`：照 `packaging/install/*.sh` 拼出 `packaging/install.sh`（施工 RL-11，`install_script.rs`）；
//! - `version`：改工作区的版本号（施工 VR-1，`version.rs`）；
//! - `order-link`、`order-seed`：macOS 排函数的链接器垫片、收回起点清单（施工 MO-3、MO-4，`order/`）。

use std::path::Path;
use std::process::ExitCode;

use crate::{dist, install_script, linux_packages, order, packaging, version};

/// 这里管的子命令。
pub const NAMES: [&str; 8] = [
    "dist",
    "dist-check",
    "packaging",
    "linux-packages",
    "install-script",
    "version",
    "order-link",
    "order-seed",
];

/// 用法里这几个子命令的那一段。
pub const USAGE: &str = "cargo xtask dist [--target <系统>] [--out <目录>] [--no-order] [--no-probe] | \
cargo xtask dist-check <压缩包或者桌面版暂存目录> | cargo xtask packaging <标签> --sums <SHA256SUMS> [--out <目录>] | \
cargo xtask linux-packages <标签> --dist <零件目录> [--out <目录>] [--nfpm <程序>] [--next] | \
cargo xtask install-script | cargo xtask version <年.月.序号> | cargo xtask order-link <cc 的参数>（macOS 排函数的链接器垫片，由 cargo xtask dist 经 cargo 调） | \
cargo xtask order-seed <目录>（收回 macOS 的起点清单）";

/// 跑子命令 `name`（在 [`NAMES`] 里）。`root` 是仓库根，`cargo` 是外面的 cargo。
pub fn run(name: &str, root: &Path, cargo: &str) -> ExitCode {
    let rest: Vec<String> = std::env::args().skip(2).collect();
    match name {
        "dist" => dist::run(root, cargo, &rest),
        "dist-check" => dist::check::run(root, &rest),
        "packaging" => packaging::run(root, dist::target_dir(root, cargo).ok(), &rest),
        "linux-packages" => linux_packages::run(root, dist::target_dir(root, cargo).ok(), &rest),
        "install-script" => install_script::run(root),
        "version" => version::run(root),
        "order-link" => order::link::run(&rest),
        _ => order::adopt::run(root, &rest),
    }
}
