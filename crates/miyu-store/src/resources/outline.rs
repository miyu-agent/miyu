//! 混合压缩的五份字（施工 CT-5）：造会话时和别的核心的字一起读；以前造的会话载入时只补这几份，不把几十份都读一遍。

use miyu_policy::OutlineTexts;

use super::{ResourceRoot, SourceError};

impl ResourceRoot {
    /// `core/compaction/` 下混合压缩用的五份。
    ///
    /// # Errors
    ///
    /// 哪一份文件读不了，写明是哪一份。
    pub fn outline_texts(&self) -> Result<OutlineTexts, SourceError> {
        let text = |name: &str| self.read(&["core", "compaction", name]);
        Ok(OutlineTexts {
            open: text("outline-open.txt")?,
            close: text("outline-close.txt")?,
            end: text("outline-end.txt")?,
            omitted: text("outline-omitted.txt")?,
            notes_retrieve: text("notes-retrieve-outline.txt")?,
        })
    }
}
