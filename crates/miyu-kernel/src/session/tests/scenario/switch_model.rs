//! 场景：换了模型，上一个报的用量不能说明这一个放得下（`internal/blueprint/compaction.md` 第一条第 1 款，施工 CT-6）。
//!
//! 走压缩代理的会话，供应商报的是折叠以后的大小，Miyu 自己的历史一直积着；换过去不一定还折叠，发出去的是整份。

use super::*;
use crate::event::CompactTrigger;
use crate::session::{Compaction, Shorten};

/// 会压缩的替身，窗口 `window`，压缩线是它减 20。
fn compacting(window: u64) -> Stage {
    let make = || {
        let mut policy = policy();
        policy.compaction = Some(Compaction {
            reserve_cap: 10,
            margin: 10,
            line_percent: 100,
            margin_percent: 100,
            tail: 0,
            lead: 0,
            price: crate::estimate::Flat {
                image: 1000,
                file: 0,
            },
            rebuild: None,
            pause: None,
            shorten: Some(Shorten {
                tries: 3,
                percent: 20,
            }),
            outline: None,
            isolate: false,
        });
        policy
    };
    let mut stage = Stage::new(make, environment("~/src/miyu"), at(0));
    stage.limits(Some(window), None);
    stage
}

/// 发一张图（估 1000 token；替身的组装原样放图，字只写个大概），供应商报 `reported`。
fn long_turn(stage: &mut Stage, reported: u64) {
    let hash = "0".repeat(64);
    let picture = format!(
        r#"{{"type":"image","blob":"sha256:{hash}","media_type":"image/jpeg","width":1280,"height":720}}"#
    );
    stage.model([Line::says("好。").reports(reported)]);
    stage.send(vec![serde_json::from_str(&picture).unwrap()]);
}

/// 换到 `n`，窗口 `window`；之后回答的是它。
fn switch(stage: &mut Stage, window: u64) {
    stage.configure("b/n");
    stage.limits_of("n", window);
}

/// 每次压缩是哪一种，照先后。
fn compactions(stage: &Stage) -> Vec<Option<CompactTrigger>> {
    stage
        .log()
        .iter()
        .filter_map(|event| match &event.body {
            Body::ContextCompacted(compacted) => Some(compacted.trigger.clone()),
            _ => None,
        })
        .collect()
}

/// 本地积了约 3000 token、报的一直是 100；换到窗口 2000 的模型：先压再发，不把整份发过去。
#[test]
fn a_history_too_big_for_the_new_model_is_compacted_before_it_is_sent() {
    let mut stage = compacting(2000);
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    assert!(compactions(&stage).is_empty(), "没换模型的照实测，不压");
    switch(&mut stage, 2000);
    stage.model([Line::says("S"), Line::says("好。").reports(50)]);
    stage.say("换好了吗");
    assert_eq!(compactions(&stage), [Some(CompactTrigger::Auto)]);
    let used = stage.requests().last().unwrap().1.used.unwrap();
    assert!(used < 2000, "压完才发，这一次是 {used}");
    // 换过去报过数以后照旧看实测，不会每说一句压一次。
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    assert_eq!(compactions(&stage).len(), 1);
}

/// 新模型窗口装得下的照旧用实测，不因为换了模型就压（施工 CT-3）。
#[test]
fn a_history_that_fits_the_new_model_keeps_the_measured_usage() {
    let mut stage = compacting(6000);
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    switch(&mut stage, 6000);
    long_turn(&mut stage, 100);
    assert!(compactions(&stage).is_empty());
    let used = stage.requests().last().unwrap().1.used.unwrap();
    assert!(used < 2000, "照实测 100 加新的一句，这一次是 {used}");
}

/// 重启以后照日志算，一样先压。
#[test]
fn after_a_restart_the_switch_is_still_seen() {
    let mut stage = compacting(2000);
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    stage.configure("b/n");
    stage.crash();
    stage.limits_of("n", 2000);
    stage.model([Line::says("S"), Line::says("好。").reports(50)]);
    stage.say("换好了吗");
    assert_eq!(compactions(&stage), [Some(CompactTrigger::Auto)]);
}

/// 摘要请求自己也放不下的：不等供应商报超长，头一次发就截好。有的中转只回一句认不出的 400，等它报就一直截不了。
#[test]
fn the_first_summary_request_after_the_switch_is_already_cut_to_fit() {
    let mut stage = compacting(2000);
    for _ in 0..5 {
        long_turn(&mut stage, 100);
    }
    switch(&mut stage, 2000);
    stage.model([Line::says("S"), Line::says("好。").reports(50)]);
    stage.say("换好了吗");
    let price = crate::estimate::Flat {
        image: 1000,
        file: 0,
    };
    let requests = stage.requests();
    let summary = &requests[requests.len() - 2].1;
    let size = crate::estimate::whole(summary, &price);
    assert!(size <= 2000, "摘要请求估 {size}，窗口 2000");
    assert_eq!(compactions(&stage), [Some(CompactTrigger::Auto)]);
}

/// 她正在回答时换的：旧模型那一次的用量写在换模型后面，照样不是新模型报的，先压再发。
#[test]
fn a_switch_while_the_old_model_is_still_answering_is_seen_too() {
    let mut stage = compacting(2000);
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    stage.model([Line::says("好。").reports(100).held()]);
    stage.say("在路上");
    stage.configure("b/n");
    stage.release_model();
    stage.limits_of("n", 2000);
    stage.model([Line::says("S"), Line::says("好。").reports(50)]);
    stage.say("换好了吗");
    assert_eq!(compactions(&stage), [Some(CompactTrigger::Auto)]);
}

/// 换过去没说话又换回来的：最近一次就是这个模型自己报的，照它算，不白压。
#[test]
fn switching_away_and_back_keeps_the_measured_usage() {
    let mut stage = compacting(2000);
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    stage.configure("b/n");
    stage.configure("deepseek/deepseek-v4");
    long_turn(&mut stage, 100);
    assert!(compactions(&stage).is_empty());
}

/// 自动压缩关着的不压，用量照实测：整份估算不交给执行器挑成员，不然剔光了，请求一直发不出去。
#[test]
fn with_automatic_compaction_off_the_request_still_goes_out() {
    let mut stage = compacting(2000);
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    stage.auto_compaction(false);
    switch(&mut stage, 2000);
    long_turn(&mut stage, 100);
    assert!(compactions(&stage).is_empty());
    let used = stage.requests().last().unwrap().1.used;
    assert!(used.is_none_or(|used| used < 2000), "{used:?}");
}

/// 跟着 `models.chat` 的会话，人改了配置：日志里没有换模型那一条，照样认得出以前的数不是现在这个模型报的。
#[test]
fn a_model_changed_in_the_config_is_seen_too() {
    let mut stage = compacting(2000);
    for _ in 0..3 {
        long_turn(&mut stage, 100);
    }
    stage.limits_of("n", 2000);
    stage.model([Line::says("S"), Line::says("好。").reports(50)]);
    stage.say("换好了吗");
    assert_eq!(compactions(&stage), [Some(CompactTrigger::Auto)]);
}
