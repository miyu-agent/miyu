//! 场景：换策略快照以后的用量（施工 PH-2，`internal/blueprint/compaction.md` 第一条第 1 款、`kernel/session.md`「换策略快照」
//! 第 4 条）。内核换快照时照新旧两份策略、同一段有效历史各组装一份，前缀的估算差、示范对话的条数差记进那一条
//! `session.policy_changed`；之后的请求用量照锚加差，重启载入照日志算回来一样。

use super::*;
use crate::assemble::Assembler;
use crate::estimate::{self, Flat, Scale};
use crate::event::Shift;
use crate::history::History;
use crate::request::Message;
use crate::session::Compaction;

/// 新快照的哈希。
const NEW: &str = "sha256:5ed1f2a0c3b4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e";

/// 窗口大到不会压。
const WINDOW: u64 = 100_000_000;

/// 图片、文件的价钱：这几个场景里没有。
const PRICE: Flat = Flat { image: 0, file: 0 };

/// 替身的组装，换上 `system`、在最前面加 `demos` 条示范对话（一问一答轮流，每条 400 字节）。
struct Padded {
    system: String,
    demos: usize,
}

impl Assembler for Padded {
    fn assemble(&self, history: &History) -> Request {
        let mut request = Listing.assemble(history);
        request.system.clone_from(&self.system);
        let demo = vec![Block::Text(Text {
            text: "d".repeat(400),
        })];
        let demos = (0..self.demos).map(|n| match n % 2 {
            0 => Message::User {
                blocks: demo.clone(),
            },
            _ => Message::Assistant {
                blocks: demo.clone(),
            },
        });
        request.messages.splice(0..0, demos);
        request.stable += self.demos;
        request
    }

    fn summarize(
        &self,
        history: &History,
        upto: Seq,
        cut: Option<Seq>,
        instructions: Option<&str>,
    ) -> Request {
        Listing.summarize(history, upto, cut, instructions)
    }

    fn summarize_isolated(
        &self,
        history: &History,
        upto: Seq,
        cut: Option<Seq>,
        instructions: Option<&str>,
    ) -> Request {
        Listing.summarize_isolated(history, upto, cut, instructions)
    }

    fn summary(&self, reply: &[Block]) -> Option<String> {
        Listing.summary(reply)
    }
}

/// 一份会估用量的策略：system 有 `system_bytes` 个字节，前面 `demos` 条示范对话。
fn padded(system_bytes: usize, demos: usize) -> Policy {
    let mut policy = policy();
    policy.assembler = std::sync::Arc::new(Padded {
        system: "s".repeat(system_bytes),
        demos,
    });
    policy.compaction = Some(Compaction {
        reserve_cap: 10,
        margin: 10,
        line_percent: 100,
        margin_percent: 100,
        tail: 0,
        lead: 0,
        price: PRICE,
        rebuild: None,
        pause: None,
        shorten: None,
        isolate: false,
    });
    policy
}

/// 先照 `before` 说一句（报 `reported`），换成 `after`，再说一句：交回换快照那一条记的差和第二次请求的用量。
fn swap_between(
    before: (usize, usize),
    after: (usize, usize),
    reported: u64,
) -> (Stage, Shift, u64) {
    let mut stage = Stage::new(
        move || padded(before.0, before.1),
        environment("~/src/miyu"),
        at(0),
    );
    stage.limits(Some(WINDOW), None);
    stage.model([Line::says("好。").reports(reported), Line::says("嗯。")]);
    stage.say("hi");
    stage.swap_policy(NEW, move || padded(after.0, after.1));
    stage.say("再说一句");
    let shift = recorded_shift(&stage);
    let used = stage.requests()[1].1.used.expect("交过限额的主请求有用量");
    (stage, shift, used)
}

/// 日志里换快照那一条记的差。
fn recorded_shift(stage: &Stage) -> Shift {
    stage
        .log()
        .iter()
        .find_map(|event| match &event.body {
            Body::PolicyChanged(changed) if changed.policy.is_some() => changed.shift,
            _ => None,
        })
        .expect("换快照记了前缀差")
}

/// 照日志算第 `k` 次请求的用量：和内核的算法一样，锚取自那一刻的日志（重启载入以后也是照它）。
fn used_from_log(stage: &Stage, k: usize) -> u64 {
    let (seen, request) = &stage.requests()[k];
    let mut history = History::default();
    for event in stage.log().iter().filter(|event| event.seq <= *seen) {
        history.append(event.clone());
    }
    estimate::usage(
        request,
        estimate::anchor(&history).as_ref(),
        &PRICE,
        Scale::ONE,
    )
}

/// 工具面、system 变大一万 token：换快照那一条记下 +10000，下一次请求的用量跟着变大，不再停在旧锚上。
#[test]
fn a_larger_prefix_raises_the_usage_after_a_swap() {
    let (stage, shift, used) = swap_between((0, 0), (40_000, 0), 500);
    assert_eq!(
        shift,
        Shift {
            tokens: 10_000,
            messages: 0
        }
    );
    assert!(used >= 500 + 10_000, "{used}");
    assert!(used < 500 + 10_000 + 100, "新增的只是几行：{used}");
    assert_eq!(used, used_from_log(&stage, 1));
}

/// 变小一万 token：用量跟着变小。
#[test]
fn a_smaller_prefix_lowers_the_usage_after_a_swap() {
    let (_, shift, used) = swap_between((40_000, 0), (0, 0), 20_000);
    assert_eq!(shift.tokens, -10_000);
    assert!(used < 20_000 - 10_000 + 100, "{used}");
    assert!(used >= 20_000 - 10_000, "{used}");
}

/// 走压缩代理：本地整段估算约一百万，供应商实测 6 万。换了快照、前缀多了一千，用量照实测加一千，不跳回整份本地估算。
#[test]
fn behind_a_compression_proxy_a_swap_stays_on_the_measure() {
    let (stage, shift, used) = swap_between((4_000_000, 0), (4_004_000, 0), 60_000);
    assert_eq!(shift.tokens, 1000);
    let whole = estimate::whole(&stage.requests()[1].1, &PRICE);
    assert!(whole > 1_000_000, "{whole}");
    assert!((61_000..61_100).contains(&used), "{used}");
}

/// 示范对话多了两条：差里记下 2，锚盖住的那一截往后挪两条，新增的只算真新来的几行。
#[test]
fn added_demos_move_what_the_anchor_covers() {
    let (stage, shift, used) = swap_between((0, 0), (0, 2), 500);
    assert_eq!(
        shift,
        Shift {
            tokens: 200,
            messages: 2
        }
    );
    let request = &stage.requests()[1].1;
    let first = &stage.requests()[0].1;
    // 锚那次请求的回复是它的第 `messages` 条；挪两条以后，之后的才是新增的。
    let covered = first.messages.len() + 1 + 2;
    let added: u64 = request.messages[covered..]
        .iter()
        .map(|message| estimate::message(message, &PRICE))
        .sum();
    assert_eq!(used, 500 + 200 + added);
}

/// 重启载入照日志算：换了快照、那一次请求没说成就重启了，载入以后的请求照样带着前缀差，和照日志算的一样。
#[test]
fn a_restart_after_a_swap_keeps_the_shift() {
    let mut stage = Stage::new(|| padded(0, 0), environment("~/src/miyu"), at(0));
    stage.limits(Some(WINDOW), None);
    stage.model([
        Line::says("好。").reports(500),
        Line::fails(ErrorClass::Auth, "no"),
        Line::says("在。"),
    ]);
    stage.say("hi");
    stage.swap_policy(NEW, || padded(40_000, 0));
    stage.say("再说一句");
    let before = stage.requests()[1].1.used.expect("有用量");
    stage.restart();
    stage.say("还在吗");
    let last = stage.requests().len() - 1;
    let after = stage.requests()[last].1.used.expect("有用量");
    assert!(before >= 10_500, "{before}");
    assert!(after >= before, "载入以后差还在：{before} {after}");
    assert!(after < before + 100, "{before} {after}");
    assert_eq!(after, used_from_log(&stage, last));
}
