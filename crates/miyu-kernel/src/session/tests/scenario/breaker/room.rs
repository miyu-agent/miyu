//! 场景：压了又满，看压缩腾没腾出地方（`internal/blueprint/compaction.md` 第十条第 5 条，施工 CT-2）。压完第一次说完了的主请求
//! 报的不超过压缩线的八成，算腾出了地方：照常压，压多少次都不停（施工 CT-6）；没腾出的照 `refills` 停（`breaker.rs`
//! 里的 `compacting_again_within_three_turns_counts_up_and_the_third_time_pauses`）。

use super::*;

/// 一轮里压完接着读文件：摘要；压完的那一次请求调 `read`、报 `report`。压缩线 100 的八成是 80：报 20 的腾出了地方，报 110 的没
/// 腾出（本来就过线，下一步又到线）。
fn compact_then_read(report: u64) -> [Line; 2] {
    [
        Line::says("S"),
        Line::calls("", &[("read", "{}")]).reports(report),
    ]
}

/// 腾出了地方的一次：压完那一次报 20，再读一个文件报 1000，下一步又到线。替身的组装不把读回来的字放进请求，读多了由报的数说。
fn roomy_then_read() -> [Line; 3] {
    let [summary, after] = compact_then_read(20);
    [
        summary,
        after,
        Line::calls("", &[("read", "{}")]).reports(1000),
    ]
}

/// 读回来的一个文件。
fn read_back() -> Play {
    Play::Done("abcd".repeat(10))
}

/// 像窗口小的模型压完接着读文件：每次都腾出了地方，走一两步又满。压缩照常有用，压多少次都不停（施工 CT-6，2026-12-29 有人反馈）。
/// 以前同一轮里的都算「很快又满」，第 7 次写暂停，之后一路涨到放不下，这一轮出错结束。
#[test]
fn compactions_that_keep_making_room_never_pause_however_quickly_it_fills_again() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    stage.model(
        (0..20)
            .flat_map(|_| roomy_then_read())
            .chain([Line::says("S"), Line::says("好。").reports(20)]),
    );
    stage.tools((0..40).map(|_| read_back()));
    stage.say("一直读");
    assert_eq!(refills(&stage), [None; 21]);
    assert!(pauses(&stage).is_empty());
    assert_eq!(stage.model_calls().last().unwrap().result, CallResult::Ok);
}

#[test]
fn a_compaction_that_made_room_after_two_that_did_not_still_goes_on() {
    // 前两次压完还报 110（过了线的八成），第三次压完报 20：看的是最近这一次，第四次照常压，从头数。
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    let lines: Vec<Line> = [compact_then_read(110), compact_then_read(110)]
        .into_iter()
        .flatten()
        .chain(roomy_then_read())
        .chain([Line::says("S"), Line::says("好。").reports(20)])
        .collect();
    stage.model(lines);
    stage.tools((0..4).map(|_| read_back()));
    stage.say("读一读");
    assert_eq!(refills(&stage), [None, Some(1), Some(2), None]);
    assert!(pauses(&stage).is_empty());
}

/// `count` 张图：替身的组装原样放进请求，一张估 50。
fn pictures(count: usize) -> Vec<Block> {
    let hash = "0".repeat(64);
    let picture = format!(
        r#"{{"type":"image","blob":"sha256:{hash}","media_type":"image/jpeg","width":1280,"height":720}}"#
    );
    (0..count)
        .map(|_| serde_json::from_str(&picture).unwrap())
        .collect()
}

/// 压完整份只有估算、估得比窗口还大（施工 CT-4，2026-12-26 主人的直播会话）：照发的那一次，输出上限至少是回答的下限，不写 0
/// （供应商回 `max_tokens is invalid`，这一轮白白出错）。
#[test]
fn an_estimate_over_the_window_never_asks_for_no_output() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    stage.model([Line::says("S"), Line::says("好。")]);
    stage.send(pictures(10));
    let (_, sent) = stage.requests().last().unwrap();
    assert_eq!(sent.output_cap, Some(10));
}

/// 压完一次都没答上的，用量整份是估的、估得比窗口还大：照样每一轮压了就发，供应商报回真数就好了（施工 CT-4、CT-6）。以前停住不发，
/// 就一直拿不到真数，直播里 18 分钟没回话。
#[test]
fn a_guess_over_the_window_never_holds_the_request_back() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for _ in 0..6 {
        stage.model([Line::says("S"), Line::fails(ErrorClass::Auth, "denied")]);
        stage.send(pictures(10));
    }
    assert!(pauses(&stage).is_empty());
    compacting_turn(&mut stage, "在吗");
    assert_eq!(stage.model_calls().last().unwrap().result, CallResult::Ok);
}

/// 用量报全 0 的（有的中转），不知道腾没腾出地方，不算腾出（施工 CT-6）：不会当成一直有用、每一步都压。
#[test]
fn a_usage_of_zero_says_nothing_about_room() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for _ in 0..3 {
        stage.model([Line::says("S"), Line::says("好。").reports(0)]);
        stage.send(pictures(4));
    }
    assert_eq!(refills(&stage), [None, Some(1), Some(2)]);
}

/// 没腾出地方的，说完了再多次也算：压完就贴着线，每走几步压一次，压了没用。
#[test]
fn a_compaction_that_made_no_room_stays_quick_however_long_it_lasted() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    let cramped = || {
        std::iter::once(Line::says("S")).chain((1..=6).map(|step| {
            let report = if step == 6 { 120 } else { 90 };
            Line::calls("", &[("read", "{}")]).reports(report)
        }))
    };
    stage.model(
        (0..3)
            .flat_map(|_| cramped())
            .chain([Line::says("好。").reports(120)]),
    );
    stage.tools((0..18).map(|_| Play::Done("ab".into())));
    stage.say("读一读");
    assert_eq!(refills(&stage), [None, Some(1), Some(2)]);
}

/// 以前的版本照「压完很快又满」写下的暂停不算（施工 CT-6）：停住过的会话，升级以后自己接着压。
#[test]
fn a_too_large_pause_written_by_an_older_version_does_not_count() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    for words in ["a", "b", "c"] {
        failed_compaction(&mut stage, words);
    }
    stage.rewrite(|event| {
        if let Body::CompactionPaused(paused) = &mut event.body {
            *paused = CompactionPaused {
                reason: PauseReason::TooLarge,
                failures: None,
                entry: Some(seq(1)),
            };
        }
    });
    line(&mut stage, 100);
    compacting_turn(&mut stage, "再来");
    assert_eq!(refills(&stage).len(), 1, "照常压");
}
