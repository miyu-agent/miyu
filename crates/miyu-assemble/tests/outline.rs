//! 场景：混合压缩（施工 CT-5，`internal/blueprint/compaction.md` 第十六条）。真内核、出厂的写法，替身照剧本回。
//!
//! 窗口 100000，输出预留 20000，余量 13000：压缩线 67000，尾巴 16000。用量照剧本报的算。

use miyu_kernel::event::{Body, ContextCompacted};
use miyu_kernel::request::{Message, Request};
use miyu_kernel::session::{Pause, Policy};
use miyu_kernel::testkit::{Line, Play, Stage};

use crate::support::outlined::outlined_policy;
use crate::support::{SUMMARIZE, check, lines, sent, stage_with, summarizes};

/// 混合压缩，步数不封。
fn hybrid() -> Policy {
    let mut policy = outlined_policy();
    policy.step_limit = None;
    policy
}

/// 再失败一次就要暂停的。
fn weary() -> Policy {
    let mut policy = hybrid();
    if let Some(compaction) = policy.compaction.as_mut() {
        compaction.pause = Some(Pause {
            failures: 1,
            turns: 3,
            refills: 3,
        });
    }
    policy
}

fn stage(policy: fn() -> Policy) -> Stage {
    let mut stage = stage_with(policy);
    stage.limits(Some(100_000), None);
    summarizes(&mut stage);
    stage
}

/// `tokens` 个 token 的输出，头尾认得出来。
fn output(tokens: usize) -> Play {
    Play::done(&format!("输出的开头{}输出的结尾", "abcd".repeat(tokens)))
}

fn read(path: &str) -> Line {
    Line::calls(
        "我看一下。",
        &[("read", &format!(r#"{{"path":"{path}"}}"#))],
    )
}

fn compactions(stage: &Stage) -> Vec<&ContextCompacted> {
    stage
        .log()
        .iter()
        .filter_map(|event| match &event.body {
            Body::ContextCompacted(compacted) => Some(&**compacted),
            _ => None,
        })
        .collect()
}

/// 发过几次摘要请求。
fn asked(stage: &Stage) -> usize {
    let asks = |request: &Request| {
        matches!(request.messages.last(), Some(Message::User { blocks })
            if format!("{blocks:?}").contains(&format!("{:?}", SUMMARIZE)[1..40]))
    };
    stage
        .requests()
        .iter()
        .filter(|(_, request)| asks(request))
        .count()
}

/// 最后一次请求发给模型的字。
fn last_request(stage: &Stage) -> String {
    let (_, request) = stage.requests().last().expect("发过请求");
    format!("{:?}", request.messages)
}

#[test]
fn finished_turns_become_a_list_without_asking_the_model() {
    let run = || {
        let mut stage = stage(hybrid);
        stage.model([
            read("src/lib.rs"),
            Line::says("入口在 main。").reports(70_000),
            Line::says("不客气。"),
        ]);
        stage.tools([output(50_000)]);
        stage.say("入口在哪");
        stage.say("谢谢");
        stage
    };
    let stage = run();
    assert_eq!(asked(&stage), 0, "没有请求过摘要");
    let compacted = compactions(&stage)[0];
    let outline = compacted.outline.as_ref().expect("是清单");
    assert!(outline.early.is_none() && outline.current.is_none());
    for kept in ["入口在哪", "我看一下。", "read: src/lib.rs"] {
        assert!(
            compacted.summary.contains(kept),
            "{kept}：{}",
            compacted.summary
        );
    }
    let sent_text = last_request(&stage);
    assert!(sent_text.contains("into the history below"), "换了一套包装");
    assert!(sent_text.contains("入口在 main。"), "她的回答还在");
    assert!(!sent_text.contains("输出的开头"), "工具的输出不要了");
    check(&sent(&stage)).expect("五条性质");
    assert_eq!(lines(&stage), lines(&run()), "同样的剧本一字不差");
}

#[test]
fn a_long_turn_still_going_is_summarized_and_the_summary_goes_when_it_ends() {
    let mut stage = stage(hybrid);
    stage.model([
        read("a.rs"),
        read("b.rs").reports(70_000),
        read("c.rs"),
        Line::says("都改好了。").reports(75_000),
        Line::says("好。"),
    ]);
    stage.tools([output(40_000), output(1_000), output(20_000)]);
    stage.say("把这几个文件都改了");
    assert_eq!(asked(&stage), 1, "长的一轮请模型写");
    let first = compactions(&stage)[0];
    let outline = first.outline.as_ref().expect("是清单");
    assert!(outline.current.is_some() && outline.early.is_none());
    assert!(first.summary.contains("把这几个文件都改了"), "原话还在");
    assert!(first.summary.contains("explore src and tests"), "摘要也在");
    // 那一轮走完了，下一次只换清单，那份摘要不再带。
    stage.say("谢谢");
    assert_eq!(asked(&stage), 1);
    let second = compactions(&stage)[1];
    let outline = second.outline.as_ref().expect("是清单");
    assert!(outline.current.is_none());
    assert!(!second.summary.contains("explore src and tests"));
    for kept in ["把这几个文件都改了", "read: a.rs", "read: c.rs"] {
        assert!(second.summary.contains(kept), "{kept}：{}", second.summary);
    }
    check(&sent(&stage)).expect("五条性质");
}

#[test]
fn only_the_finished_turns_go_when_that_is_enough() {
    let mut stage = stage(hybrid);
    stage.model([
        read("old.rs"),
        Line::says("看过了。").reports(50_000),
        read("new.rs").reports(70_000),
        Line::says("改好了。"),
    ]);
    stage.tools([output(45_000), output(18_000)]);
    stage.say("先看旧的");
    stage.say("再改新的");
    assert_eq!(asked(&stage), 0);
    let compacted = compactions(&stage)[0];
    assert!(compacted.summary.contains("read: old.rs"));
    assert!(!compacted.summary.contains("new.rs"), "正在干的不动");
    assert!(last_request(&stage).contains("输出的结尾"), "它看到的还在");
}

#[test]
fn a_chat_with_nothing_to_drop_is_merged_and_only_the_latest_turns_are_listed() {
    let mut stage = stage(hybrid);
    let long = |k: usize| format!("第 {k} 件事 {}", "abcd".repeat(3_000));
    let count = 12;
    stage.model((0..count).map(|k| Line::says(&long(k)).reports(6_000 * (k as u64 + 1))));
    for k in 0..count {
        stage.say(&long(k));
    }
    assert_eq!(asked(&stage), 1);
    let compacted = compactions(&stage)[0];
    let outline = compacted.outline.as_ref().expect("是清单");
    let early = outline.early.expect("最早的合成了摘要");
    assert!(compacted.summary[..early.bytes as usize].contains("explore src and tests"));
    assert!(!outline.turns.is_empty());
    let listed: u64 = outline.turns.iter().map(|turn| turn.bytes).sum();
    assert!(listed <= 10_000 * 4, "留着的不超过窗口的一成：{listed}");
    check(&sent(&stage)).expect("五条性质");
}

#[test]
fn what_the_person_asked_to_keep_is_written_by_the_model() {
    let mut stage = stage(hybrid);
    stage.model([
        read("src/lib.rs"),
        Line::says("入口在 main。"),
        Line::says("好。"),
    ]);
    stage.tools([output(30_000)]);
    stage.say("入口在哪");
    stage.request_compaction(Some("保留路径"));
    assert_eq!(asked(&stage), 1);
    let compacted = compactions(&stage)[0];
    assert_eq!(compacted.instructions.as_deref(), Some("保留路径"));
    assert!(compacted.outline.as_ref().expect("是清单").early.is_some());
}

#[test]
fn compacting_by_hand_with_no_request_costs_nothing() {
    let mut stage = stage(hybrid);
    stage.model([
        read("src/lib.rs"),
        Line::says("入口在 main。").reports(31_000),
    ]);
    stage.tools([output(30_000)]);
    stage.say("入口在哪");
    stage.request_compaction(None);
    assert_eq!(asked(&stage), 0);
    assert!(compactions(&stage)[0].outline.is_some());
}

#[test]
fn when_the_summary_keeps_failing_titles_are_better_than_stopping() {
    let mut stage = stage(weary);
    stage.model([
        read("a.rs"),
        read("b.rs").reports(70_000),
        Line::says("改好了。"),
    ]);
    stage.tools([output(40_000), output(1_000)]);
    stage.say("把这几个文件都改了");
    assert_eq!(asked(&stage), 0);
    assert!(compactions(&stage)[0].summary.contains("read: a.rs"));
}

#[test]
fn the_background_summary_is_only_asked_for_when_a_list_will_not_do() {
    // 起压线 = 67000 − 750（提前量压在压缩线的四分之一以内）。
    fn early() -> Policy {
        let mut policy = hybrid();
        if let Some(compaction) = policy.compaction.as_mut() {
            compaction.lead = 16_000;
        }
        policy
    }
    let mut stage = stage(early);
    stage.prepare(true);
    stage.model([
        read("src/lib.rs"),
        Line::says("入口在 main。").reports(66_500),
        Line::says("不客气。").reports(66_999),
        Line::says("好。"),
    ]);
    stage.tools([output(48_000)]);
    for words in ["入口在哪", "谢谢", "再见"] {
        stage.say(words);
    }
    assert!(stage.prepares().is_empty(), "不用先请模型写");
    assert_eq!(asked(&stage), 0);
    assert_eq!(compactions(&stage).len(), 1);
}
