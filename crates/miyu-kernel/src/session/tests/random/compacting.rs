//! 随机测试的策略和模型的限额（施工 6-2 上）：压缩的数很小，限额另用一串随机数交，好让压缩和别的输入交错。压后重建
//! 的数也很小，几段的模板短，一眼认得出（施工 6-5）。手动压缩（施工 6-8）、清空（施工 6-8 补）也各用一串随机数。

use super::*;
use crate::event::DreamEnded;

/// 随机测试的策略：一个回合最多请求 [`STEP_LIMIT`] 次；`attended` 是有没有人能确认、回答。压缩的数很小：替身的
/// 组装一条事件约五个 token，几十条就过线（施工 6-2 上）。提前量 40（施工 6-11 下从 20 放大）：窗口 300 的 G 是 40，
/// 到线时在路上的那一次尾巴才放得下、走得到「等它」。熔断的数调松了（施工 6-6 上）：8 个回合内又到线算快、连着 2 次就暂停，
/// 随机的会话难得连着压好几次，照出厂的 3、3 长跑也走不到暂停。
/// `isolate` 是快照里有没有隔离式那句 system（施工 6-6 下）：没有的，摘要回复里调了工具照失败算，连续失败才走得到。
pub(super) fn random_policy(attended: bool, isolate: bool) -> Policy {
    let mut limited = policy();
    // 问人的那一件脚本里不能调（施工 M-2）：看守断言调它的都当场拒、一条都不记（`watch/nested.rs`）。
    limited
        .tools
        .get_mut(super::watch::nested::CLICALL_OFF)
        .unwrap()
        .clicall = false;
    limited.step_limit = Some(STEP_LIMIT);
    limited.peers = super::peering::LIMITS;
    limited.attended = attended;
    limited.compaction = Some(Compaction {
        reserve_cap: 10,
        margin: 10,
        line_percent: 100,
        margin_percent: 100,
        tail: 30,
        lead: 40,
        price: crate::estimate::Flat {
            image: 50,
            file: 50,
        },
        rebuild: Some(crate::session::Rebuild {
            files: 2,
            file_tokens: 20,
            total: 30,
            min_window: 100,
            candidates: 3,
            skills: None,
        }),
        pause: Some(crate::session::Pause {
            failures: 3,
            turns: 8,
            refills: 2,
        }),
        shorten: Some(crate::session::Shorten {
            tries: 3,
            percent: 20,
        }),
        outline: None,
        isolate,
    });
    let template = |source: &str| crate::template::Template::parse(source).unwrap();
    limited.notes = Some(crate::session::Notes {
        files: template("<files/>"),
        files_more: template("<more {count}/>"),
        retrieve: template("<retrieve {upto}/>"),
        retrieve_outline: None,
        too_large: template("<too-large {files}/>"),
        todos: None,
        uncovered: Some(template("<uncovered {from}-{to}/>")),
    });
    limited
}

/// 在路上的请求报超长，另用一串随机数：原来那串输入不跟着错开。只在捣乱的种子里，有请求在路上时，十回里有一回；
/// 一半说了超多少。摘要请求的走截短（施工 6-6 中），主请求的走被动压缩（施工 6-7）。
pub(super) fn some_overflow(rng: &mut Rng, watch: &Watch) -> Option<Input> {
    let seen = watch
        .summarizing()
        .or_else(|| watch.asking_main())
        .filter(|_| !watch.calm)?;
    if rng.below(10) != 0 {
        return None;
    }
    let excess = (rng.below(2) == 0).then(|| 5 * (1 + rng.below(20)));
    Some(Input::ModelEnded {
        sent: None,
        bound: None,
        at: at(45),
        seen,
        usage: None,
        cost: None,
        error: Some(CallError {
            class: ErrorClass::ContextTooLong,
            message: "413".to_string(),
            status: None,
            retry_after_ms: None,
        }),
        wait_ms: None,
        excess,
        failover: false,
    })
}

/// 模型的限额，另用一串随机数：原来那串输入不跟着错开。三十回里有一回；窗口多半小到几十条事件就过线，偶尔没有
/// 窗口、窗口很大（施工 6-2 上）。
pub(super) fn some_limits(rng: &mut Rng) -> Option<Input> {
    if rng.below(30) != 0 {
        return None;
    }
    let window = match rng.below(6) {
        0 => None,
        1 => Some(100_000),
        2 => Some(120),
        3 => Some(200),
        _ => Some(300),
    };
    let max_output = (rng.below(2) == 0).then_some(5);
    // 三回里有一回是别的模型的（施工 CT-6）：换过模型的，以前报的用量不是它报的。
    let model = match rng.below(3) {
        0 => "other",
        _ => "deepseek-v4",
    };
    Some(Input::Limits(Limits {
        model: Model {
            endpoint: ProviderId::parse("deepseek").unwrap(),
            model: ModelName::parse(model).unwrap(),
        },
        window,
        max_output,
        images: None,
        blind: false,
        identity: None,
    }))
}

/// 手动压缩，另用一串随机数：原来那串输入不跟着错开（施工 6-8）。空闲时三十回里有一回，回合开着时六十回里一回
/// （该被拒）；要求一半不附，一半里多半是一句话，偶尔只有空白（当没附）。
pub(super) fn some_compact(rng: &mut Rng, watch: &Watch, next_id: &mut u64) -> Option<Input> {
    let chance = if watch.turn_open() { 60 } else { 30 };
    if rng.below(chance) != 0 {
        return None;
    }
    let instructions = match rng.below(4) {
        0 | 1 => None,
        2 => Some("keep the plan".to_string()),
        _ => Some("  ".to_string()),
    };
    Some(compact_now(next_command(next_id), instructions))
}

/// 编号是 `n` 的命令：主人要手动压缩。
fn compact_now(n: u64, instructions: Option<String>) -> Input {
    Input::Command(Received {
        id: id(n),
        by: person(),
        at: at(n % 60),
        command: Command::Compact { instructions },
    })
}

/// 清掉待办（施工 D-3 再补），另用一串随机数：随机的会话从不写待办，回回该被拒，`nothing_to_clear`。一百五十回里一回。
pub(super) fn some_clear_todos(rng: &mut Rng, next_id: &mut u64) -> Option<Input> {
    if rng.below(150) != 0 {
        return None;
    }
    let n = next_command(next_id);
    Some(Input::Command(Received {
        id: id(n),
        by: person(),
        at: at(n % 60),
        command: Command::ClearTodos,
    }))
}

/// 交整理的结果（施工 DR-1），另用一串随机数：九个种子里有一个，一百五十回里一回，什么时候都收下。命令编号也另用（照这串
/// 随机数的状态，一个种子里不会重），不占原来那串的编号：别的种子、原来那串输入一点不变，少见的路照旧走得到。
pub(super) fn some_end_dream(rng: &mut Rng, seed: u64) -> Option<Input> {
    if seed % 9 != 7 || rng.below(150) != 0 {
        return None;
    }
    let n = rng.0;
    let ended = DreamEnded {
        given: u32::try_from(rng.below(5)).unwrap_or(0),
        revised: u32::try_from(rng.below(3)).unwrap_or(0),
        retired: u32::try_from(rng.below(3)).unwrap_or(0),
        summary: rng.below(2) == 0,
        stopped: rng.below(4) == 0,
    };
    Some(Input::Command(Received {
        id: id(n),
        by: person(),
        at: at(n % 60),
        command: Command::EndDream(ended),
    }))
}

/// 清空上下文，另用一串随机数：原来那串输入不跟着错开（施工 6-8 补）。空闲时六十回里有一回，回合开着时一百二十回里一回
/// （该被拒）。
pub(super) fn some_clear(rng: &mut Rng, watch: &Watch, next_id: &mut u64) -> Option<Input> {
    let chance = if watch.turn_open() { 120 } else { 60 };
    if rng.below(chance) != 0 {
        return None;
    }
    let n = next_command(next_id);
    Some(Input::Command(Received {
        id: id(n),
        by: person(),
        at: at(n % 60),
        command: Command::Clear,
    }))
}
