//! 混合压缩装进快照的字和数（`internal/blueprint/compaction.md` 第十六条，施工 CT-5）：清单的包装、取回指路，和几个上限。以前造的
//! 快照里没有，读成没有：那些会话整份换成摘要，和以前一样。

use miyu_assemble::OutlineWrap;
use miyu_kernel::session::Outlining;
use miyu_kernel::template::Template;
use serde::{Deserialize, Serialize};

use crate::rebuild::template;
use crate::snapshot::BuildError;

/// 混合压缩的字（`compaction/` 下）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineTexts {
    /// 检查点的开头（`outline-open.txt`）。
    pub open: String,
    /// 清单的收尾（`outline-close.txt`）。
    pub close: String,
    /// 检查点的结尾（`outline-end.txt`）。
    pub end: String,
    /// 太长的一句中间省掉的（`outline-omitted.txt`）。
    pub omitted: String,
    /// 取回指路（`notes-retrieve-outline.txt`）：字段 `upto`。
    pub notes_retrieve: String,
}

/// 混合压缩的数（`compaction.md`「对外的样子」的策略数据）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineNumbers {
    /// 人的一句话至多多少 token。
    pub said: u64,
    /// 清单超过窗口的百分之几就合最早的几轮。
    pub most_percent: u64,
    /// 合过以后，摘要连同留着的几轮至多是窗口的百分之几。
    pub kept_percent: u64,
    /// 光换清单至少要省下百分之几。
    pub least_percent: u64,
}

/// 出厂的数（照 LiteMiyu 御剑版）：一句话 4000 token，清单过了窗口的 20% 就合、留 10%，省不到 20% 的不换。
pub const OUTLINE: OutlineNumbers = OutlineNumbers {
    said: 4_000,
    most_percent: 20,
    kept_percent: 10,
    least_percent: 20,
};

impl OutlineNumbers {
    /// 交给内核的样子。
    pub(crate) fn kernel(self) -> Outlining {
        Outlining {
            said: self.said,
            most_percent: self.most_percent,
            kept_percent: self.kept_percent,
            least_percent: self.least_percent,
        }
    }
}

impl OutlineTexts {
    /// 交给组装器的包装。
    pub(crate) fn wrap(&self) -> OutlineWrap {
        OutlineWrap {
            open: self.open.clone(),
            close: self.close.clone(),
            end: self.end.clone(),
            omitted: self.omitted.clone(),
        }
    }

    /// 取回指路的模板，试换过字段。
    ///
    /// # Errors
    ///
    /// 模板坏了。
    pub(crate) fn retrieve(&self) -> Result<Template, BuildError> {
        template(&self.notes_retrieve, &["upto"])
    }
}
