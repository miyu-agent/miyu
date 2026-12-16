//! 命令输出是二进制的（施工 SH-4，`internal/blueprint/tools/shell.md`「怎么走」第 9 条）：交给她的不是那些字节，是一句
//! `Binary output, {bytes} bytes, not shown.`，退出码那几行照旧。`shell` 和脚本共用同一份截法，两个都测。脚本用 Python 写字节，
//! 三个平台都跑；`shell` 那条用 `head -c`，只在 Unix 上。

use serde_json::json;

use crate::script::text;
use crate::support::Site;

#[cfg(unix)]
#[tokio::test]
async fn a_binary_command_output_becomes_one_line() {
    use miyu_kernel::event::Said;

    let site = Site::new();
    let done = site
        .done(
            "shell",
            json!({ "command": "head -c 2000 /dev/zero; exit 3", "description": "Test" }),
        )
        .await;
    assert!(done.error);
    assert_eq!(
        text(&done),
        "Binary output, 2000 bytes, not shown.\nExit code 3\n"
    );
    assert_eq!(
        done.human,
        Some(Said::new("software/basesystem/shell/exited").with("code", "3")),
        "给人看的说法照旧"
    );
}

#[tokio::test]
async fn a_binary_script_output_becomes_one_line() {
    let site = Site::new();
    site.file(
        "scripts/bytes.py",
        b"#!/usr/bin/env python3\n# Description: Write bytes.\nimport sys\nsys.stdout.buffer.write(bytes(range(256)) * 8)\n",
    );
    let done = site.script("scripts/bytes.py", json!({})).await;
    assert!(!done.error, "{}", text(&done));
    assert_eq!(text(&done), "Binary output, 2048 bytes, not shown.\n");
}
