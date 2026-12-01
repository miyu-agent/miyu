//! `cargo xtask install-script`（施工 RL-11，打包施工单 v2 第五节「行数红线」）：照 `packaging/install/*.sh`（[`PARTS`] 的先后）拼出
//! `packaging/install.sh`。`curl … | sh` 下载的地址不变，所以拼好的那一份照旧提交进仓库；改脚本改那几份，再跑这个命令，测试守着
//! 两边一样。
//!
//! - `head.sh`：说明、发版公钥、认语言、几样小工具；
//! - `ui.sh`：屏幕上的样子（分步打勾、颜色、出错时印日志的最后几行）；
//! - `release.sh`：读订阅挑版本、下载、核签名和 SHA-256；
//! - `home.sh`：装进家目录、从家目录卸；
//! - `system.sh`：认包管理器、装和卸系统包；
//! - `main.sh`：读参数，照参数走哪一条。

use std::fs;
use std::path::Path;
use std::process::ExitCode;

/// 拼的先后。
pub const PARTS: [&str; 6] = [
    "head.sh",
    "ui.sh",
    "release.sh",
    "home.sh",
    "system.sh",
    "main.sh",
];

/// 拼好的那一份，相对仓库根。
pub const PATH: &str = "packaging/install.sh";

/// 几份在这个目录里，相对仓库根。
const DIR: &str = "packaging/install";

/// 照 [`PARTS`] 的先后拼出来。
///
/// # Errors
///
/// 哪一份读不了。
pub fn joined(root: &Path) -> Result<String, String> {
    let mut text = String::new();
    for part in PARTS {
        let path = root.join(DIR).join(part);
        text.push_str(
            &fs::read_to_string(&path).map_err(|error| format!("{}：{error}", path.display()))?,
        );
    }
    Ok(text)
}

/// `cargo xtask install-script`：写 `packaging/install.sh`。
pub fn run(root: &Path) -> ExitCode {
    let written = joined(root).and_then(|text| {
        fs::write(root.join(PATH), text).map_err(|error| format!("{PATH}：{error}"))
    });
    match written {
        Ok(()) => {
            println!("写好了 {PATH}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("install-script：{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask 在仓库根下")
            .to_path_buf()
    }

    /// 提交进仓库的 `install.sh` 就是那几份拼起来的：改了一份忘了拼的会红。
    #[test]
    fn the_committed_script_is_the_parts_joined() {
        let committed = fs::read_to_string(root().join(PATH)).expect("读得了");
        assert!(
            committed == joined(&root()).expect("拼得起来"),
            "{PATH} 和 {DIR}/*.sh 拼出来的不一样：改完那几份跑 cargo xtask install-script"
        );
        assert!(committed.starts_with("#!/bin/sh\n"), "第一行是 #!/bin/sh");
    }

    /// 每一份都在 500 行以内（施工通用约束），拼好的那一份不算。
    #[test]
    fn every_part_stays_small() {
        for part in PARTS {
            let text = fs::read_to_string(root().join(DIR).join(part)).expect("读得了");
            assert!(text.lines().count() <= 500, "{part} 超过 500 行");
        }
    }
}
