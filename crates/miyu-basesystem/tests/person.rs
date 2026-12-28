//! 给人跑一条命令（施工 SH-1 上，设计 57，`internal/blueprint/tools/shell.md`「给人跑」）：真的起进程，三个平台都跑。交回结构化的
//! 结果；人打的 `sleep` 照跑，她的同一句照旧被拒；叫停的整组杀、交回到这时的输出；不跑命令的工具没有这个钩子。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;

use miyu_tool::{Halt, PersonCommand, PersonEnd, PersonLive, PersonRun};

use crate::support::{Site, tool};

/// 这台机器上的写法。
fn script<'a>(unix: &'a str, windows: &'a str) -> &'a str {
    if cfg!(windows) { windows } else { unix }
}

/// 在临时目录里替人跑 `command`，`halt` 照给的。
async fn run(command: &str, halt: Halt) -> PersonRun {
    let shell = tool("shell");
    let running = shell
        .run_for_person(
            PersonCommand {
                command: command.to_string(),
                cwd: std::env::temp_dir(),
                keep: None,
            },
            halt,
            PersonLive::none(),
        )
        .expect("shell 有这个钩子");
    tokio::time::timeout(Duration::from_secs(60), running)
        .await
        .expect("一分钟内跑完")
        .expect("起得来")
}

#[tokio::test]
async fn a_command_comes_back_as_its_exit_and_output() {
    let ran = run(
        script(
            "echo hi; echo oops >&2; exit 3",
            "Write-Output hi; [Console]::Error.WriteLine('oops'); exit 3",
        ),
        Halt::new(),
    )
    .await;
    assert_eq!(ran.ended, PersonEnd::Exited);
    assert_eq!((ran.exit, ran.signal), (Some(3), None));
    assert!(
        ran.text.contains("hi\n") && ran.text.contains("oops\n"),
        "{:?}",
        ran.text
    );
    assert_eq!(ran.omitted, 0);
}

/// 边跑边交（施工 BG-1）：第一行在命令还睡着时就交来了，比第二行早出至少一秒；交来的换好了行尾，接起来就是整份输出。
#[tokio::test]
async fn what_it_prints_comes_while_it_runs() {
    let got: Arc<Mutex<Vec<(Instant, String)>>> = Arc::default();
    let seen = Arc::clone(&got);
    let live = PersonLive::new(move |text| {
        seen.lock()
            .unwrap()
            .push((Instant::now(), text.to_string()))
    });
    let shell = tool("shell");
    let running = shell
        .run_for_person(
            PersonCommand {
                command: script(
                    "echo first; sleep 2; echo second",
                    "Write-Output first; Start-Sleep -Seconds 2; Write-Output second",
                )
                .to_string(),
                cwd: std::env::temp_dir(),
                keep: None,
            },
            Halt::new(),
            live,
        )
        .expect("shell 有这个钩子");
    let ran = tokio::time::timeout(Duration::from_secs(60), running)
        .await
        .expect("一分钟内跑完")
        .expect("起得来");
    assert_eq!(ran.exit, Some(0));
    let got = got.lock().unwrap().clone();
    let whole: String = got.iter().map(|(_, text)| text.as_str()).collect();
    // Windows 上 PowerShell 可能另往标准错误写 CLIXML（`shell/clixml.rs`），只看两行都在、行尾换好了。
    match cfg!(windows) {
        true => assert!(
            whole.contains("first\n") && whole.contains("second\n") && !whole.contains("\r\n"),
            "{got:?}"
        ),
        false => assert_eq!(whole, "first\nsecond\n", "{got:?}"),
    }
    let at = |word: &str| {
        got.iter()
            .find(|(_, text)| text.contains(word))
            .map(|(at, _)| *at)
            .expect("交来了")
    };
    assert!(
        at("second").duration_since(at("first")) >= Duration::from_secs(1),
        "第一行没等命令跑完就交来了：{got:?}"
    );
}

#[tokio::test]
async fn a_person_may_sleep_where_she_may_not() {
    let sleep = script("sleep 2", "Start-Sleep -Seconds 2");
    let ran = run(sleep, Halt::new()).await;
    assert_eq!(
        (ran.ended, ran.exit),
        (PersonEnd::Exited, Some(0)),
        "人打的照跑"
    );
    let site = Site::new();
    let done = site
        .done("shell", json!({ "command": sleep, "description": "Wait" }))
        .await;
    assert!(done.error, "她的照旧拒");
    assert_eq!(
        done.human.map(|said| said.key),
        Some("software/basesystem/shell/no-sleep".to_string())
    );
}

#[tokio::test]
async fn halting_kills_it_and_keeps_what_it_printed() {
    let halt = Halt::new();
    let later = halt.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        later.halt();
    });
    let ran = run(
        script(
            "echo first; sleep 30",
            "Write-Output first; Start-Sleep -Seconds 30",
        ),
        halt,
    )
    .await;
    assert_eq!(ran.ended, PersonEnd::Interrupted);
    assert_eq!((ran.exit, ran.signal), (None, None));
    assert!(ran.text.contains("first"), "{:?}", ran.text);
    assert!(ran.duration_ms < 30_000, "没等它睡完");
}

#[tokio::test]
async fn a_tool_that_runs_no_commands_has_no_hook() {
    let read = tool("read");
    let none = read.run_for_person(
        PersonCommand {
            command: "echo hi".to_string(),
            cwd: std::env::temp_dir(),
            keep: None,
        },
        Halt::new(),
        PersonLive::none(),
    );
    assert!(none.is_none());
}
