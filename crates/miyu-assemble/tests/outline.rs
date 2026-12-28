//! 场景：混合压缩（施工 CT-5，`internal/blueprint/compaction.md` 第十六条）。真内核、出厂的写法，替身照剧本回。
//!
//! 窗口 100000，输出预留 20000，余量 13000：压缩线 67000，尾巴 16000。用量照剧本报的算。

use miyu_kernel::event::{Body, ContextCompacted, EndReason, ErrorClass, Question, Response};
use miyu_kernel::id::CallId;
use miyu_kernel::request::{Message, Request};
use miyu_kernel::session::{Pause, Policy};
use miyu_kernel::testkit::{Line, Play, Stage};

use crate::support::outlined::outlined_policy;
use crate::support::{SUMMARIZE, check, lines, sent, stage_with, summarizes};

mod failing;

/// 混合压缩，步数不封。
fn hybrid() -> Policy {
    let mut policy = outlined_policy();
    policy.step_limit = None;
    policy
}

/// 再失败一次就要暂停的。
fn weary() -> Policy {
    tiring(1)
}

/// 出厂的：连着三次。
fn patient() -> Policy {
    tiring(3)
}

fn tiring(failures: u32) -> Policy {
    let mut policy = hybrid();
    if let Some(compaction) = policy.compaction.as_mut() {
        compaction.pause = Some(Pause {
            failures,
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

/// 刚读回来、她还没看过的工具结果（施工 CT-6）：比尾巴的预算大也原样留着，只压它前面的。
#[test]
fn results_she_has_not_read_yet_are_kept_word_for_word() {
    let mut stage = stage(hybrid);
    stage.model([
        read("a.rs"),
        read("b.rs").reports(45_000),
        Line::says("都改好了。").reports(30_000),
    ]);
    stage.tools([
        output(40_000),
        Play::done(&format!(
            "没看过的开头{}没看过的结尾",
            "abcd".repeat(25_000)
        )),
    ]);
    stage.say("把这几个文件都改了");
    assert_eq!(compactions(&stage).len(), 1);
    let sent_text = last_request(&stage);
    assert!(sent_text.contains("没看过的开头") && sent_text.contains("没看过的结尾"));
    assert!(!sent_text.contains("输出的开头"), "看过的压掉了");
    check(&sent(&stage)).expect("五条性质");
}

/// 每一步都说很多的一轮，清单自己就超过窗口的两成：请模型写。
fn wordy(stage: &mut Stage, then: impl IntoIterator<Item = Line>) {
    let long = "abcd".repeat(6_000);
    let step = |path: &str| Line::calls(&long, &[("read", &format!(r#"{{"path":"{path}"}}"#))]);
    stage.model([
        step("a.rs"),
        step("b.rs"),
        step("c.rs"),
        step("d.rs"),
        step("e.rs").reports(70_000),
    ]);
    stage.model(then);
    stage.tools((0..5).map(|_| output(8_000)));
    stage.say("把这几个文件都改了");
}

#[test]
fn a_list_over_a_fifth_of_the_window_is_summarized() {
    let mut stage = stage(hybrid);
    wordy(&mut stage, [Line::says("都改好了。").reports(20_000)]);
    assert_eq!(asked(&stage), 1, "清单超过两成，请模型写");
    let compacted = compactions(&stage)[0];
    let outline = compacted.outline.as_ref().expect("是清单");
    assert!(outline.early.is_some() && outline.current.is_none());
    assert!(compacted.summary.contains("explore src and tests"));
    check(&sent(&stage)).expect("五条性质");
}

/// 摘要没写成的（施工 CT-6）：换清单接着干，这一轮不出错结束。
#[test]
fn a_summary_that_fails_falls_back_to_the_list() {
    let mut stage = stage(hybrid);
    stage.summarize_with(SUMMARIZE, Line::fails(ErrorClass::Auth, "denied"));
    wordy(&mut stage, [Line::says("都改好了。").reports(40_000)]);
    let compacted = compactions(&stage);
    assert_eq!(compacted.len(), 1);
    let outline = compacted[0].outline.as_ref().expect("是清单");
    assert!(outline.early.is_none(), "没有摘要");
    assert!(compacted[0].summary.contains("read: d.rs"));
    assert!(!compacted[0].summary.contains("read: e.rs"), "没看过的留着");
    assert!(last_request(&stage).contains("read: a.rs"));
    assert!(matches!(
        &stage.log().last().expect("有事件").body,
        Body::TurnEnded(ended) if ended.reason == EndReason::Completed
    ));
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

/// 一轮里读 `rounds` 回，回回到线：每回先读一份大的，再读一份小的时到线。
fn keeps_hitting_the_line(stage: &mut Stage, rounds: usize) {
    for _ in 0..rounds {
        stage.model([read("big.rs"), read("small.rs").reports(70_000)]);
        stage.tools([output(40_000), output(1_000)]);
    }
    stage.model([Line::says("都改好了。").reports(30_000)]);
    stage.say("把这几个文件都改了");
}

fn completed(stage: &Stage) -> bool {
    matches!(&stage.log().last().expect("有事件").body,
        Body::TurnEnded(ended) if ended.reason == EndReason::Completed)
}

/// 供应商报放不下，可以前一直报小数的（压缩代理不再折叠了）：照样压得动，不发注定放不下的摘要请求。
#[test]
fn too_long_after_small_reports_is_still_compacted() {
    let mut stage = stage(hybrid);
    stage.summarize_with(
        SUMMARIZE,
        Line::fails(ErrorClass::ContextTooLong, "too long"),
    );
    let steps = 20;
    stage.model((0..steps).map(|_| read("big.rs").reports(9_000)));
    stage.model([
        Line::says("看完了。").reports(9_000),
        Line::fails(ErrorClass::ContextTooLong, "too long"),
        Line::says("在。").reports(9_000),
    ]);
    stage.tools((0..steps).map(|_| output(15_000)));
    stage.say("都看一遍");
    stage.say("在吗");
    assert_eq!(asked(&stage), 0);
    assert_eq!(compactions(&stage).len(), 1);
    assert!(completed(&stage));
}

/// 那一轮接着干的几步，排在它的摘要后面。
#[test]
fn steps_after_the_running_summary_come_after_it() {
    let mut stage = stage(hybrid);
    stage.model([
        read("a.rs"),
        read("b.rs").reports(70_000),
        read("c.rs").reports(30_000),
        read("d.rs").reports(70_000),
        Line::says("都改好了。").reports(30_000),
    ]);
    stage.tools([output(40_000), output(1_000), output(8_000), output(2_000)]);
    stage.say("把这几个文件都改了");
    assert_eq!(asked(&stage), 1, "第二次替代掉的不长，光换清单");
    let last = compactions(&stage)[1];
    let at = |what: &str| last.summary.find(what).unwrap_or_else(|| panic!("{what}"));
    assert!(at("read: a.rs") < at("explore src and tests"));
    assert!(at("explore src and tests") < at("read: b.rs"));
    check(&sent(&stage)).expect("五条性质");
}

/// 她问、人答了的，回答是人的话：换成清单也留原文。认的是日志里人答过那一次调用，哪件工具问的都一样。
#[test]
fn what_the_person_answered_is_kept_word_for_word() {
    let mut stage = stage(hybrid);
    stage.model([
        read("asks.rs"),
        read("big.rs"),
        Line::says("好，保留。").reports(75_000),
        Line::says("在。").reports(9_000),
    ]);
    let questions: Vec<Question> = serde_json::from_str(
        r#"[{"question":"旧的 build 目录要删掉，还是保留？","options":[{"label":"删掉"},{"label":"保留"}]}]"#,
    )
    .expect("一道题");
    stage.tools([Play::Asks(questions), output(30_000)]);
    stage.say("清一清");
    let reply = stage
        .log()
        .iter()
        .rfind(|event| matches!(&event.body, Body::MessageAssistant(_)))
        .expect("有回复")
        .seq;
    stage.reply(
        CallId::new(reply, 1).expect("第一次调用"),
        vec![Response {
            picked: vec!["保留".to_string()],
            text: Some("下周二之前都别动它".to_string()),
            notes: None,
            attachments: Vec::new(),
        }],
    );
    stage.say("在吗");
    let compacted = compactions(&stage);
    assert_eq!(compacted.len(), 1);
    assert!(compacted[0].summary.contains("下周二之前都别动它"));
}

/// 前面几乎没什么可压的，放得下就先发：压了也腾不出地方，还白白断了缓存。
#[test]
fn nothing_is_compacted_when_there_is_next_to_nothing_before_the_last_step() {
    let mut stage = stage(hybrid);
    stage.model([
        read("a.rs").reports(70_000),
        Line::says("看完了。").reports(70_000),
    ]);
    stage.tools([output(4_000)]);
    stage.say("看一下");
    assert_eq!(compactions(&stage).len(), 0);
    assert!(completed(&stage));
}

/// 一次读回来的占了大半个窗口，整份还放得下的，先发给她看，看过了再压（施工 CT-6）；次次如此也次次看得到。
#[test]
fn a_big_result_is_shown_to_her_once_before_it_is_compacted() {
    let mut stage = stage(hybrid);
    let rounds = 4;
    for _ in 0..rounds {
        stage.model([read("big.rs").reports(9_000)]);
    }
    stage.model([Line::says("都看完了。").reports(60_000)]);
    let marked = |n: usize| Play::done(&format!("第{n}份的开头{}", "abcd".repeat(55_000)));
    stage.tools((0..rounds).map(marked));
    stage.say("都看一遍");
    let requests: Vec<String> = stage
        .requests()
        .iter()
        .map(|(_, request)| format!("{:?}", request.messages))
        .collect();
    for n in 0..rounds {
        let mark = format!("第{n}份的开头");
        assert!(
            requests.iter().any(|text| text.contains(&mark)),
            "第 {n} 份她没看到"
        );
    }
    assert!(completed(&stage));
}
