//! 后台命令的输出是二进制的（施工 SH-5，`internal/blueprint/session/tools.md`「后台命令」、`tools/jobs.md`「怎么走」第 3 条）：真的
//! `shell` 放到后台写两千个 NUL，回报不带最后一段，只说有多少字、用 `jobs output` 读；她读的那一页是一句
//! `Binary output, 2000 bytes, not shown.`；乱码字一个都不进请求。到时挪到后台的：挪过去以后写的二进制照这一步，回报不带最后
//! 一段；挪过去以前写的照 SH-4 换成那一句，之后的文本照旧带上，同一份回报里不矛盾。写字节用 `head -c`，只在 Unix 上跑。
#![cfg(unix)]

use miyu_kernel::event::{Body, JobReason};
use miyu_session::testkit::{Play, Script};

use crate::support::jobs::*;
use crate::support::*;

/// 交给模型的一次请求，照调试样子写成一段字：NUL 写成 `\0`，U+FFFD 照原样。
fn seen(script: &Script, n: usize) -> String {
    format!("{:?}", script.requests()[n].1.messages)
}

#[tokio::test]
async fn a_binary_background_output_stays_out_of_the_report() {
    let home = Home::outside_temp();
    let args = serde_json::json!({ "command": "head -c 2000 /dev/zero", "description": "Dump", "run_in_background": true })
        .to_string();
    let read = serde_json::json!({ "action": "output", "id": "j1" }).to_string();
    let script = Script::new([
        Play::calls(&[("shell", args.as_str())]),
        Play::Says("放出去了。"),
        Play::calls(&[("jobs", read.as_str())]),
        Play::Says("看到了。"),
    ]);
    let handle = home.create_as(&script, &base_system(), full(&home)).await;
    talk(&handle, "cmd-1", "后台跑一下").await;
    let log = until_logged(&home, handle.id(), |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            == 2
    })
    .await;
    let [(_, reported)] = reports(&log)[..] else {
        panic!("记了一条结束：{log:#?}")
    };
    assert_eq!(reported.reason, JobReason::Exited);
    assert_eq!(reported.tail, None, "二进制的最后一段不带");
    assert_eq!(reported.chars, Some(2000));
    let woke = seen(&script, 2);
    assert!(
        woke.contains("Output: 2000 characters, readable with jobs output."),
        "{woke}"
    );
    let read = seen(&script, 3);
    assert!(
        read.contains("Binary output, 2000 bytes, not shown."),
        "{read}"
    );
    assert!(
        !read.contains('\u{FFFD}') && !read.contains("\\0"),
        "{read}"
    );
    until_idle(&home).await;
}

/// 前台跑 `command`，500 毫秒到时挪到后台。
async fn moved(command: &str) -> miyu_kernel::event::JobReported {
    let home = Home::outside_temp();
    let args = serde_json::json!({ "command": command, "description": "Dump", "timeout": 500 })
        .to_string();
    let script = Script::new([
        Play::calls(&[("shell", args.as_str())]),
        Play::Says("在后台跑着。"),
        Play::Says("看到了。"),
    ]);
    let handle = home.create_as(&script, &base_system(), full(&home)).await;
    talk(&handle, "cmd-1", "跑一下").await;
    let log = until_logged(&home, handle.id(), |log| {
        log.iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count()
            == 2
    })
    .await;
    let [(_, reported)] = reports(&log)[..] else {
        panic!("记了一条结束：{log:#?}")
    };
    let reported = reported.clone();
    let woke = seen(&script, script.requests().len() - 1);
    assert!(
        !woke.contains('\u{FFFD}') && !woke.contains("\\0"),
        "{woke}"
    );
    until_idle(&home).await;
    reported
}

#[tokio::test]
async fn binary_written_after_the_move_stays_out_of_the_report() {
    let reported = moved("echo before; sleep 1; head -c 2000 /dev/zero").await;
    assert_eq!(reported.tail, None);
}

#[tokio::test]
async fn binary_written_before_the_move_is_one_line_in_the_report() {
    let reported = moved("head -c 2000 /dev/zero; sleep 1.5; echo after").await;
    assert_eq!(
        reported.tail.as_deref(),
        Some("Binary output, 2000 bytes, not shown.\nafter\n"),
        "挪过去以前的照 SH-4 是那一句，之后的文本照旧"
    );
}
