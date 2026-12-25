//! 场景：压了又满，看压缩腾没腾出地方（`internal/blueprint/compaction.md` 第十条第 5 条，施工 CT-2）。压完第一次说完了的主请求
//! 报的不超过压缩线的八成，算腾出了地方：照常压，连着到了 `refills` 的两倍（出厂 6 次）才停；没腾出的照 `refills` 停（`breaker.rs`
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

#[test]
fn reading_on_after_compactions_that_made_room_pauses_only_at_twice_the_count() {
    // 像窗口小的模型压完接着读文件：每次都腾出了地方，连着压 6 次不停；第 7 次到了策略的 3 的两倍，写暂停，放不下的不发。
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    stage.model((0..6).flat_map(|_| roomy_then_read()));
    stage.tools((0..12).map(|_| read_back()));
    stage.say("读一读");
    let expected: Vec<Option<u32>> = std::iter::once(None).chain((1..6).map(Some)).collect();
    assert_eq!(refills(&stage), expected);
    assert_eq!(
        pauses(&stage)
            .iter()
            .map(|paused| paused.reason.clone())
            .collect::<Vec<_>>(),
        [PauseReason::TooLarge]
    );
}

#[test]
fn a_compaction_that_made_room_after_two_that_did_not_still_goes_on() {
    // 前两次压完还报 110（过了线的八成），第三次压完报 20：看的是最近这一次，第四次照常压，不停。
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
    assert_eq!(refills(&stage), [None, Some(1), Some(2), Some(3)]);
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

/// 暂停着、压完还没有一次说完了的请求（施工 CT-4）：用量整份是估的，不算明知放不下，照发，供应商报回真数。以前一直不发，就一直
/// 拿不到真数，直播里 18 分钟没回话。
#[test]
fn while_paused_a_guess_alone_does_not_hold_the_request_back() {
    let mut stage = breaking(Some(PAUSE));
    one_turn_then_line(&mut stage);
    // 每一轮压完，主请求都出错：一直没有真数，压到暂停。
    for _ in 0..3 {
        stage.model([Line::says("S"), Line::fails(ErrorClass::Auth, "denied")]);
        stage.send(pictures(10));
    }
    stage.model([Line::fails(ErrorClass::Auth, "denied")]);
    stage.send(pictures(10));
    assert_eq!(pauses(&stage).len(), 1);
    let asked = stage.requests().len();
    stage.model([Line::says("好。").reports(120)]);
    stage.say("在吗");
    assert_eq!(stage.requests().len(), asked + 1, "照发");
    assert_eq!(
        stage.model_calls().last().unwrap().result,
        CallResult::Ok,
        "答上了"
    );
}
