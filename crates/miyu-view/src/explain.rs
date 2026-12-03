//! 出错说明（终端蓝图 `tui.md`「正文」第 4 条，原样搬进核心）：供应商的原话照样写；几种 HTTP 状态码、几种要人动手的分类
//! （图片太大，施工 IMG-1）前面加一句人话；内核自己查出来的只写分类的人话。收尾那一行、压缩失败那一条都照它。

use miyu_kernel::event::CallError;

use crate::words::{self, Words, keys};

/// 内核自己查出来的分类：原话是给运行日志的英文诊断，只写人话。
const KERNEL_CLASSES: [&str; 7] = [
    "no_model",
    "cooling",
    "bad_stream",
    "empty_reply",
    "bad_summary",
    "compaction_paused",
    "output_limit",
];

/// 前面加一句分类的人话的（施工 IMG-1）：原话只说哪张图超了多少，人要知道怎么办。状态码有人话的照状态码的。
const HINTED_CLASSES: [&str; 1] = ["image_too_large"];

/// 限速的分类：没给状态码的当 429。
const RATE_LIMITED: (&str, u16) = ("rate_limited", 429);

/// 出错说明，照 `words` 的语言。
pub(crate) fn explain(error: &CallError, words: &dyn Words) -> String {
    let said = error.message.trim();
    let class = error.class.as_str();
    if KERNEL_CLASSES.contains(&class) {
        return class_name(class, words);
    }
    let status = error
        .status
        .or((class == RATE_LIMITED.0).then_some(RATE_LIMITED.1));
    let hint = status
        .and_then(|s| words::say(words, &format!("{}/{s}", keys::STATUS), &[]))
        .or_else(|| {
            HINTED_CLASSES
                .contains(&class)
                .then(|| words::say(words, &format!("{}/{class}", keys::CLASS), &[]))
                .flatten()
        });
    match hint {
        Some(head) if said.is_empty() => head,
        Some(head) => words::say(
            words,
            keys::REASON_WITH,
            &[("head", head.clone()), ("message", said.to_string())],
        )
        .unwrap_or(head),
        None if said.is_empty() => class_name(class, words),
        None => said.to_string(),
    }
}

/// 出错的分类写成人话；认不得的照原样。
fn class_name(class: &str, words: &dyn Words) -> String {
    words::say(words, &format!("{}/{class}", keys::CLASS), &[]).unwrap_or_else(|| class.to_string())
}
