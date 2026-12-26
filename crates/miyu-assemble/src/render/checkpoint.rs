//! 检查点那一块（施工 CT-5 从 `render.rs` 挪出来：那边到了行数上限）。

use std::collections::BTreeMap;

use miyu_kernel::event::ContextCompacted;
use miyu_kernel::history::History;

use crate::tag::defuse;
use crate::texts::Texts;

/// 检查点那一块（`kernel/request.md`「组装」第 2 条）：包装的开头、摘要、摘要的收尾、代码写的几段、重读的文件、包装的
/// 结尾。摘要、重读的原文原样放，不转义：一个是模型自己写的多行正文，一个是文件本来的样子；只中和提前写出的摘要、文件、
/// 包装的收尾（施工 AS-10，`tag::defuse`：文件是工作区里的任意内容）。重读的原文照 blob 从有效历史取，取不到的那一份整块
/// 不写（施工 6-5）。混合压缩的清单换一套包装（施工 CT-5），别的一样。
pub(super) fn checkpoint_block(
    history: &History,
    compacted: &ContextCompacted,
    texts: &Texts,
) -> String {
    let outline = texts
        .outline
        .as_ref()
        .filter(|_| compacted.outline.is_some());
    let (open, close, end) = match outline {
        Some(wrap) => (&wrap.open, &wrap.close, &wrap.end),
        None => (
            &texts.checkpoint_open,
            &texts.checkpoint_close,
            &texts.checkpoint_end,
        ),
    };
    let summary = defuse(&compacted.summary, &[close, end]);
    let mut block = format!("{open}{summary}{close}{}", compacted.notes);
    if let Some(wrap) = &texts.restored {
        for file in &compacted.restored {
            let Some(text) = history.recalled(&file.blob) else {
                continue;
            };
            let fields = BTreeMap::from([("path", file.path.as_str())]);
            block.push_str(&wrap.open.render(&fields).unwrap_or_default());
            block.push_str(&defuse(text, &[&wrap.close, end]));
            block.push_str(&wrap.close);
        }
    }
    block.push_str(end);
    block
}
