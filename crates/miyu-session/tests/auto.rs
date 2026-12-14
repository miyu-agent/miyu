//! 自动压缩的总开关（施工 AC-1，`internal/blueprint/compaction.md` 第二条第 2 条、第十五条第 7 条）：配置 `compaction.auto = false`
//! 的，过了压缩线照发，不压、也不提前压；手动压缩照常。开着的另见 `prepare_log.rs`。

use miyu_kernel::event::{Body, Purpose};
use miyu_kernel::session::Command;
use miyu_session::testkit::{Play, Script};

use crate::support::routing::configs;
use crate::support::{Home, ask, say, stop, until_turn_ends, watch};

#[tokio::test]
async fn switched_off_in_the_config_the_request_over_the_line_is_still_sent() {
    let mut home = Home::new();
    home.configs = configs("[compaction]\nauto = false\n", &[]);
    // 数同 `prepare.rs`：第三轮过了压缩线。
    let script = Script::new([Play::Says("好。"), Play::Says("嗯。"), Play::Says("行。")])
        .window(105_263)
        .reports(77_000);
    let handle = home.create(&script).await;
    let mut pushes = watch(&handle).await;
    for (id, words) in [
        ("cmd-1", "a".repeat(70_000)),
        ("cmd-2", "hi".to_string()),
        ("cmd-3", "b".repeat(20_000)),
    ] {
        ask(&handle, id, say(&words)).await.expect("会话在跑");
        until_turn_ends(&mut pushes).await;
    }
    stop(&handle).await;
    let log = home.log(handle.id());
    assert!(
        !log.iter().any(|event| matches!(&event.body,
            Body::ModelCalled(called) if called.purpose == Some(Purpose::Compaction))),
        "关着的不压、也不提前压"
    );
    assert!(
        !log.iter()
            .any(|event| matches!(&event.body, Body::ContextCompacted(_))),
        "一个字节都不改"
    );
    assert_eq!(script.requests().len(), 3, "三轮各一次主请求");
}

#[tokio::test]
async fn a_session_switch_changes_the_reported_line_only_at_the_next_turn() {
    let home = Home::new();
    let script = Script::new([Play::Says("好"), Play::Says("嗯")]).window(105_263);
    let handle = home.create(&script).await;
    let mut pushes = watch(&handle).await;
    let line = handle.limits().compaction_line;
    assert!(line.is_some());
    for (id, send, disabled) in [("off", "one", true), ("on", "two", false)] {
        let before = handle.limits();
        ask(&handle, id, Command::SetAutoCompactionDisabled { disabled })
            .await
            .expect("会话在跑");
        assert_eq!(handle.limits(), before);
        ask(&handle, send, say("继续")).await.expect("会话在跑");
        until_turn_ends(&mut pushes).await;
        assert_eq!(
            handle.limits().compaction_line,
            if disabled { None } else { line }
        );
    }
    stop(&handle).await;
}
