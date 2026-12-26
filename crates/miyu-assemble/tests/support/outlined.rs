//! 混合压缩（施工 CT-5）：做它的策略，和一次压缩换成了什么。

use miyu_kernel::event::{Body, Event};
use miyu_kernel::session::{Outlining, Policy};

use super::policy;

/// 同 [`policy()`]，照出厂的数做混合压缩（施工 CT-5）。
pub fn outlined_policy() -> Policy {
    let mut policy = policy();
    if let Some(compaction) = policy.compaction.as_mut() {
        compaction.outline = Some(Outlining {
            said: 4_000,
            most_percent: 20,
            kept_percent: 10,
            least_percent: 20,
        });
    }
    policy
}

/// 这一条是混合压缩的，换成了什么：随机日志数走到过哪几种。
pub fn became(event: &Event) -> Option<&'static str> {
    let Body::ContextCompacted(compacted) = &event.body else {
        return None;
    };
    let outline = compacted.outline.as_ref()?;
    Some(match (&outline.early, &outline.current) {
        // 随机日志里替身报的用量是固定的，省不下东西，走不到这一种：在 `outline.rs`。
        (None, None) => "只换成清单",
        (Some(_), _) => "最早的几轮合成摘要",
        (None, Some(_)) => "没走完的那一轮写成摘要",
    })
}
