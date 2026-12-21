//! 哪些思考标成摘要（施工 THS-1，`internal/blueprint/drivers/openai-responses.md`「怎么走：解码」第 6 条）：只有供应商在接口里明说了
//! 的，也就是 `response.reasoning_summary_text.delta` 的字，和 `response.output_item.done` 的 `summary` 里给的整段。
//! `response.reasoning_text.delta` 是原样的思考，不标。不照模型名、供应商名、字的样子猜：原样的思考里也会有单独一行的加粗。

use miyu_kernel::accumulate::Delta;

use super::{ItemKind, Opened};

/// 供应商说 `text` 是摘要、接着就要交它：它是这一块的第一段字的，先交一次标记（[`Delta::Summary`]）。
///
/// 开块时还不知道这一项给的是摘要还是原样的思考，所以在这里才交。同一项里两种都有的（少见的中转站）照第一段字算：先来的是原样的，
/// 后面的摘要不再标，头的条目那时已经开了。空的不标；指到思考以外的项上的也不标，累积器只收思考块的。
pub(super) fn mark(out: &mut Vec<Delta>, opened: &Opened, text: &str) {
    let index = opened.index;
    if opened.item == ItemKind::Reasoning && !opened.streamed && !text.is_empty() {
        out.push(Delta::Summary { index });
    }
}
