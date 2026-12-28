//! 人打的命令不限时（施工 TO-1）；给了时限的到时整组杀（施工 SH-1 上，留着给测试换短的）。

use std::path::Path;

use super::*;
use crate::common::Common;

fn shell() -> Shell {
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let common = Common::load(&resources).expect("资源目录里的字读得出来");
    Shell::load(&resources, common).expect("shell 读得出来")
}

#[tokio::test]
async fn a_command_past_its_time_is_killed_with_what_it_printed() {
    let shell = shell();
    let script = if cfg!(windows) {
        "Write-Output first; Start-Sleep -Seconds 30"
    } else {
        "echo first; sleep 30"
    };
    let command = PersonCommand {
        command: script.to_string(),
        cwd: std::env::temp_dir(),
        keep: None,
    };
    let ran = shell
        .person_within(
            command,
            (Halt::new(), PersonLive::none()),
            Duration::from_millis(1500),
        )
        .await
        .expect("起得来");
    assert_eq!(ran.ended, PersonEnd::TimedOut);
    assert_eq!((ran.exit, ran.signal), (None, None));
    assert!(ran.text.contains("first"), "{:?}", ran.text);
    assert!(ran.duration_ms < 30_000, "整组杀了，没等它睡完");
}

/// 施工 TO-1：人打的命令一直等到它自己结束，`Duration::MAX` 交给 `recv_timeout` 不会当场算到时。
#[tokio::test]
async fn a_person_s_command_has_no_time_limit() {
    assert_eq!(PERSON_WAIT, Duration::MAX);
    let shell = shell();
    let script = if cfg!(windows) {
        "Write-Output first; Start-Sleep -Seconds 2; Write-Output second"
    } else {
        "echo first; sleep 2; echo second"
    };
    let command = PersonCommand {
        command: script.to_string(),
        cwd: std::env::temp_dir(),
        keep: None,
    };
    let ran = shell
        .person(command, Halt::new(), PersonLive::none())
        .await
        .expect("起得来");
    assert_eq!(ran.ended, PersonEnd::Exited);
    assert_eq!(ran.exit, Some(0));
    assert!(ran.text.contains("second"), "{:?}", ran.text);
    assert!(ran.duration_ms >= 2_000, "等它睡完了");
}
