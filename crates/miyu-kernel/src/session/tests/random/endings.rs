//! 模型的一次请求怎么收场（随机测试的执行器替身）：多半正常说完，四回里有一回出错，照几类抽。摘要请求报超长另用一串随机数
//! （`compacting.rs` 的 `some_overflow`）。

use super::*;
use crate::event::Usage;

/// 说完了的结局：四回里有一回出错，出错的带着供应商说的要等多久（施工 3-5 下）、端口说换没换端点（施工 8-9）。多半是可以
/// 重试的 503；也有限速的（等 3 秒，或者 10 分钟：太久不等）、认证失败的（不重试）；端口换了端点的（认证失败当场换，限速的
/// 别的都在冷却、等 3 秒），全在冷却的（等最早恢复的 3 秒，或者 10 分钟：太久不等）。
pub(super) fn some_ending(rng: &mut Rng) -> (Option<CallError>, Option<u64>, bool) {
    if rng.below(4) > 0 {
        return (None, None, false);
    }
    let (class, message, wait, failover) = match rng.below(16) {
        0 => (ErrorClass::Auth, "401", None, false),
        1 => (ErrorClass::RateLimited, "429", Some(3000), false),
        2 => (ErrorClass::RateLimited, "429", Some(600_000), false),
        3 => (ErrorClass::Auth, "401", None, true),
        4 => (ErrorClass::RateLimited, "429", Some(3000), true),
        5 => (
            ErrorClass::Cooling,
            "all candidates cooling",
            Some(3000),
            false,
        ),
        6 => (
            ErrorClass::Cooling,
            "all candidates cooling",
            Some(600_000),
            false,
        ),
        _ => (ErrorClass::Retryable, "503", None, false),
    };
    let error = CallError {
        class,
        message: message.to_string(),
        status: None,
        retry_after_ms: None,
    };
    (Some(error), wait, failover)
}

/// 说完了的报多少用量：照序号造，不多取随机数（原来那串输入不跟着错开）。两回里有一回报，和替身的组装差不多大（一条事件约
/// 五个 token）；别的不报，有的供应商就是这样。报过的才知道明知放不下（施工 CT-4）。
pub(super) fn reported(seen: Seq, ok: bool) -> Option<Usage> {
    (ok && seen.get().is_multiple_of(2)).then(|| Usage {
        uncached: seen.get() * 5,
        cache_read: 0,
        cache_write: 0,
        output: 5,
        reasoning: None,
        context: None,
    })
}
