//! 扩展的标准错误在运行中按大小轮换（施工 AUD-8，审计 M-7）：原来整个接在一个文件上、只在拉起前看一次大小，对面一直写就一直
//! 长；现在核心一行行读出来写，满 10 MiB 换一份、只留一份，停下的照旧带最后几行。

use std::sync::Arc;

use crate::support::extensions::*;
use crate::support::*;

/// 包 `id` 的日志目录里核心记的标准错误（`stderr`、`stderr.1`……）一共多少字节、几份。
fn stderr_files(home: &Home, id: &str) -> (u64, usize) {
    let dir = home.root.package_logs(id);
    let sizes: Vec<u64> = std::fs::read_dir(&dir)
        .expect("有日志目录")
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("stderr"))
        .map(|entry| entry.metadata().map_or(0, |meta| meta.len()))
        .collect();
    (sizes.iter().sum(), sizes.len())
}

/// 审计 M-7 缩小了的重现：扩展一口气往标准错误写 24 MiB 再退出（审计里是每秒 1 MB 一直写）。原来一个文件长到 24 MiB；现在
/// 满 10 MiB 换一份，盘上一共不过两份。
#[tokio::test]
async fn a_flood_on_stderr_is_rotated_while_it_runs() {
    let home = Home::new();
    let program = Program::new();
    let flood = format!("errs:{}", 24 << 20);
    install(
        &home,
        "echo",
        &program.name(),
        "manual",
        &steps(&[&flood, "err:last words", "exit:1"]),
    );
    let core = core(&home, quick());
    let mut client = Client::connect(Arc::clone(&core));
    client.hello().await;
    call(&mut client, "extension.enable", "echo").await;
    let stopped = until_state(&mut client, "echo", |one| one["state"] == "stopped").await;
    assert!(
        stopped["stderr"]
            .as_str()
            .is_some_and(|tail| tail.ends_with("last words")),
        "停下的带最后几行：读完了才记状态"
    );
    let (bytes, files) = stderr_files(&home, "echo");
    assert!(bytes <= 2 * miyu_log::LIMIT, "盘上 {bytes} 字节");
    assert_eq!(files, 2, "正在写的和换下的一份");
}
