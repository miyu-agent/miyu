//! 子代理的回报末尾写还有谁在跑（施工 SA-1，#91）：收尾标签后面一句，记着的编号照派它时的标题写，逗号接起来，标题照模板的
//! 规矩转义；空的写没有别的在跑；没记的（以前的日志）、快照里没有那几份字的（以前造的）和原来逐字节一样。

use super::*;

/// 第一轮派出去子代理 `j2`（查 CI 为什么红）、`j3`（看日志）、`j5`（改文档）、`j6`（标题里带引号和尖括号），说完了。
fn three() -> Log {
    let mut log = Log::new();
    let asked = log.say("分头去做");
    log.start(asked);
    let call = log.reply_calling("派出去。");
    let agent = |job: &str, title: &str, n: u32| {
        format!(
            r#"{{"kind":"job.started","job":"{job}","what":"agent","title":{},"session":"01a0d78c-ca52-7d19-8b64-00000000000{n}"}}"#,
            serde_json::to_string(title).unwrap()
        )
    };
    let effects = [
        agent("j2", "查 CI 为什么红", 2),
        agent("j3", "看日志", 3),
        agent("j5", "改文档", 5),
        agent("j6", "改 \"<docs>\"", 6),
    ]
    .join(",");
    let body = format!(r#"{{"call_id":"{call}","status":"ok","blocks":[],"effects":[{effects}]}}"#);
    log.push(KERNEL, "tool.result", &body);
    log.reply(&format!("[{}]", text_json("派出去了。")));
    log.end("completed");
    log
}

/// `j2` 报完了，记着的还在跑的是 `running`。
fn done(running: Option<&[u64]>) -> ChildReported {
    ChildReported {
        running: running.map(|jobs| jobs.iter().map(|&n| JobId::new(n).unwrap()).collect()),
        ..child(
            ChildReason::Done,
            "CI 红在 macOS：测试的临时目录在 /var 下，/var 是链接，安全打开不走链接，拒绝了。先把临时目录换成真实路径就好。",
            false,
            false,
        )
    }
}

#[test]
fn the_others_still_running_follow_the_closing_tag() {
    let log = three();
    let texts = shipped();
    let block = |running| subagent(log.history(), &done(running), &texts);
    assert_eq!(
        block(Some(&[3, 5])).as_deref(),
        Some(include_str!(
            "../../../../../internal/designs/samples/reports/subagent-running.txt"
        ))
    );
    // 标题带引号、尖括号的照模板的规矩转义，伪造不了标签；编号、标题外面的引号照原样。
    let escaped = block(Some(&[6])).unwrap();
    assert!(
        escaped.ends_with("Still running: j6 \"改 \\u0022\\u003cdocs\\u003e\\u0022\".\n"),
        "{escaped}"
    );
    assert_eq!(
        block(Some(&[])).as_deref(),
        Some(include_str!(
            "../../../../../internal/designs/samples/reports/subagent-none-running.txt"
        ))
    );
}

#[test]
fn without_a_record_or_the_texts_the_block_is_unchanged() {
    let log = three();
    let before = include_str!("../../../../../internal/designs/samples/reports/subagent-done.txt");
    assert_eq!(
        subagent(log.history(), &done(None), &shipped()).as_deref(),
        Some(before)
    );
    // 以前造的快照：那三份是空的，记着的也不写。
    let old = JobTexts {
        subagent_running: Template::parse("").unwrap(),
        subagent_running_job: Template::parse("").unwrap(),
        subagent_none_running: String::new(),
        ..shipped()
    };
    for running in [Some(&[3u64, 5][..]), Some(&[][..]), None] {
        assert_eq!(
            subagent(log.history(), &done(running), &old).as_deref(),
            Some(before)
        );
    }
}
