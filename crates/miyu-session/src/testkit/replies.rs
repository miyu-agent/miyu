//! 剧本里怎么拼一次回复：说完一句、报用量、按块切（施工 CT-3 从 `testkit.rs` 拆出来，过了 500 行）。

use miyu_kernel::accumulate::{Delta, Kind};
use miyu_kernel::event::Usage;

use crate::port::Reports;

/// 说完一句：正文分成 `pieces` 段交出去，报用量：60 没命中、40 命中、10 输出。
pub(super) fn says(reports: Reports, text: &str, pieces: usize, usage: Option<Usage>) {
    for delta in text_block(text, pieces) {
        reports.delta(delta);
    }
    reports.ended(usage, None, None, None);
}

/// 剧本报的用量：60 没命中、`cached` 命中（没设的是 40）、10 输出。
pub(super) fn usage(cached: u64) -> Usage {
    Usage {
        uncached: 60,
        cache_read: cached,
        cache_write: 0,
        output: 10,
        reasoning: None,
        context: None,
    }
}

/// 一块正文：开始，全文分成 `pieces` 段（按字切），收全。
pub(super) fn text_block(text: &str, pieces: usize) -> Vec<Delta> {
    block(0, Kind::Text, text, pieces)
}

/// 第 `index` 块，种类是 `kind`：开始，全文分成 `pieces` 段（按字切），收全。
pub(super) fn block(index: usize, kind: Kind, text: &str, pieces: usize) -> Vec<Delta> {
    let chars: Vec<char> = text.chars().collect();
    let size = chars.len().div_ceil(pieces.max(1)).max(1);
    let mut deltas = vec![Delta::Start { index, kind }];
    for piece in chars.chunks(size) {
        deltas.push(Delta::Text {
            index,
            text: piece.iter().collect(),
        });
    }
    deltas.push(Delta::End { index });
    deltas
}
