//! 摘要写不成、写得不能用的（施工 CT-6）：换清单接着干，不停住、不干等、不一直花钱请求。

use super::*;

/// 摘要一直写不成的（施工 CT-6）：试三次就不再花钱请求，换清单接着干。
#[test]
fn a_model_that_never_writes_a_summary_is_asked_three_times_at_most() {
    let mut stage = stage(patient);
    stage.summarize_with(SUMMARIZE, Line::fails(ErrorClass::Auth, "denied"));
    keeps_hitting_the_line(&mut stage, 8);
    assert_eq!(asked(&stage), 3);
    assert_eq!(compactions(&stage).len(), 8);
    assert!(completed(&stage));
}

/// 摘要把重试用光了的，接着发的主请求照样有自己的几次重试。
#[test]
fn the_retries_a_summary_used_up_are_not_charged_to_the_next_request() {
    let mut stage = stage(hybrid);
    stage.summarize_with(SUMMARIZE, Line::fails(ErrorClass::Retryable, "502"));
    stage.model([
        read("a.rs"),
        read("b.rs").reports(70_000),
        Line::fails(ErrorClass::Retryable, "502"),
        Line::says("都改好了。").reports(30_000),
    ]);
    stage.tools([output(40_000), output(1_000)]);
    stage.say("把这几个文件都改了");
    assert!(completed(&stage));
    assert_eq!(asked(&stage), 3, "有清单可换的只再来两次，不干等");
}

/// 写回来的摘要自己比窗口还大的不收，换清单：收下了以后每一句都发不出去。
#[test]
fn a_summary_bigger_than_the_window_is_not_taken() {
    let mut stage = stage(patient);
    let endless = format!("<summary>{}</summary>", "又说一遍。".repeat(40_000));
    stage.summarize_with(SUMMARIZE, Line::says(&endless));
    keeps_hitting_the_line(&mut stage, 2);
    assert_eq!(compactions(&stage).len(), 2);
    assert!(compactions(&stage).iter().all(|compacted| {
        let outline = compacted.outline.as_ref().expect("是清单");
        outline.current.is_none() && outline.early.is_none()
    }));
    assert!(completed(&stage));
}

/// 一步并行读回来的几份加起来比窗口还大，摘要请求注定超长（施工 CT-6）：截几次就罢手，换清单接着干，不一直重发。
#[test]
fn a_step_bigger_than_the_window_does_not_ask_for_a_summary_forever() {
    let mut stage = stage(patient);
    stage.summarize_with(
        SUMMARIZE,
        Line::fails(ErrorClass::ContextTooLong, "too long"),
    );
    let reads: Vec<(&str, &str)> = (0..8).map(|_| ("read", r#"{"path":"big.rs"}"#)).collect();
    stage.model([
        Line::calls("一起看。", &reads).reports(9_000),
        Line::says("看完了。").reports(9_000),
    ]);
    stage.tools((0..8).map(|_| output(20_000)));
    stage.say("都看一遍");
    assert!(asked(&stage) <= 5, "发了 {} 次", asked(&stage));
    assert_eq!(compactions(&stage).len(), 1);
    assert!(completed(&stage));
}

/// 出厂的次数，带后台提前压。
fn preparing() -> Policy {
    let mut policy = patient();
    if let Some(compaction) = policy.compaction.as_mut() {
        compaction.lead = 16_000;
    }
    policy
}

/// 后台那份摘要一直写不成的，同样算数：过了起压线不是每一步都再请求一回。
#[test]
fn a_background_summary_that_keeps_failing_is_given_up_too() {
    let mut stage = stage(preparing);
    stage.prepare(true);
    stage.prepare_model((0..20).map(|_| Line::fails(ErrorClass::Auth, "denied")));
    stage.summarize_with(SUMMARIZE, Line::fails(ErrorClass::Auth, "denied"));
    stage.model([read("a.rs").reports(30_000)]);
    for _ in 0..12 {
        stage.model([read("b.rs").reports(66_000)]);
    }
    stage.model([Line::says("都改好了。").reports(30_000)]);
    stage.tools([output(30_000)]);
    stage.tools((0..12).map(|_| output(1_000)));
    stage.say("把这几个文件都改了");
    assert!(completed(&stage));
    assert_eq!(stage.prepares().len(), 3);
}

/// 后台写不成、当场写得成的（只许一个并发的供应商，后台那次总和主请求撞上）：到线了当场写，不是从此只剩清单。
#[test]
fn a_background_that_keeps_failing_leaves_the_foreground_to_write() {
    let mut stage = stage(preparing);
    stage.prepare(true);
    stage.prepare_model((0..40).map(|_| Line::fails(ErrorClass::RateLimited, "429")));
    stage.summarize_with(SUMMARIZE, Line::says("<summary>S</summary>"));
    keeps_hitting_the_line(&mut stage, 8);
    assert!(completed(&stage));
    let times = compactions(&stage).len();
    assert!(times >= 3);
    assert_eq!(asked(&stage), times, "每次压缩都是当场写的");
}

/// 后台那份摘要先写好了，主请求却出错要再来：没看过的结果只有失败的那一次带着，不换上，再来的照样带着它。
#[test]
fn a_background_summary_does_not_cover_what_she_has_not_read() {
    let mut stage = stage(preparing);
    stage.prepare(true);
    stage.prepare_model((0..4).map(|_| Line::says("<summary>S</summary>")));
    stage.model([
        read("a.rs").reports(30_000),
        read("big.rs").reports(40_000),
        Line::fails(ErrorClass::Retryable, "502"),
        Line::says("看完了。").reports(68_000),
    ]);
    stage.tools([
        output(20_000),
        Play::done(&format!("没看过的开头{}", "abcd".repeat(26_000))),
    ]);
    stage.say("都看一遍");
    assert_eq!(stage.prepares().len(), 1);
    assert!(last_request(&stage).contains("没看过的开头"));
    assert!(completed(&stage));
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

/// 供应商叫等很久的：有清单可换，不等。
#[test]
fn a_summary_told_to_wait_long_is_not_waited_for() {
    let mut stage = stage(hybrid);
    stage.summarize_with(
        SUMMARIZE,
        Line::fails(ErrorClass::RateLimited, "429").waits(60_000),
    );
    keeps_hitting_the_line(&mut stage, 5);
    assert_eq!(asked(&stage), 5, "每次只请求一回，也不因此不再试");
    assert_eq!(compactions(&stage).len(), 5);
    assert!(completed(&stage));
}
