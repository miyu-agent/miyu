//! 扣减表（施工 DL-4，设计 `54-下载量和排序.md` 第六节）：GitHub 把收录下载包文件也算进 `download_count`，DL-4 以前每趟收录
//! 把每个包文件下一遍，下载次数被刷高了。软件源仓库根目录的 `download-offsets.toml` 记每个发布文件要减去几次，由软件源仓库
//! `tools/` 下的脚本照收录的运行记录算出来：
//!
//! ```toml
//! ["github.com/miyu-agent/miyu-embed"]
//! "embed-0.1.3-linux-x86_64.miyu" = 350
//! ```
//!
//! - 键是来源仓库（同索引的 `origin`，不分大小写）和发布文件的名字；同名的文件在几个发布里都有的，几个加起来再减。
//! - 减到 0 为止，不出现负数；表里没有的不减；没有这份文件的一个都不减，和以前一样。
//! - 表换了（[`Offsets::fingerprint`] 不一样了），`stats.json` 攒的旧天数是照旧表算的，和新表减出来的数一减会差一大截：
//!   从头攒（[`super::count`]），近 7 天的趋势 7 天以后再有。

use std::collections::BTreeMap;
use std::path::Path;

use sha2::{Digest, Sha256};
use toml_edit::Document;

/// 规则目录里扣减表的文件名。
pub const FILE: &str = "download-offsets.toml";

/// 扣减表：来源仓库（小写）到发布文件名到要减的次数。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Offsets(BTreeMap<String, BTreeMap<String, u64>>);

impl Offsets {
    /// 读规则目录 `dir` 里的 `download-offsets.toml`；没有的是空表。
    ///
    /// # Errors
    ///
    /// 读不了、写错了（不是一个仓库一张表、次数不是非负整数）：英文一句。
    pub fn read(dir: &Path) -> Result<Offsets, String> {
        let path = dir.join(FILE);
        if !path.exists() {
            return Ok(Offsets::default());
        }
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{FILE}: {error}"))?;
        Offsets::parse(&text)
    }

    /// 照全文读。
    ///
    /// # Errors
    ///
    /// 同 [`Offsets::read`]。
    pub fn parse(text: &str) -> Result<Offsets, String> {
        let document = Document::parse(text.to_string())
            .map_err(|error| format!("{FILE}: {}", error.message().trim()))?;
        let mut offsets = BTreeMap::new();
        for (origin, item) in document.as_table() {
            let table = item
                .as_table_like()
                .ok_or_else(|| format!("{FILE}: {origin} must be a table"))?;
            let mut files = BTreeMap::new();
            for (name, value) in table.iter() {
                let count = value
                    .as_integer()
                    .and_then(|count| u64::try_from(count).ok())
                    .ok_or_else(|| format!("{FILE}: {origin}.{name} must be a whole number"))?;
                files.insert(name.to_string(), count);
            }
            offsets.insert(origin.to_ascii_lowercase(), files);
        }
        Ok(Offsets(offsets))
    }

    /// 来源仓库 `origin` 的发布文件 `name` 要减几次。
    #[must_use]
    pub fn of(&self, origin: &str, name: &str) -> u64 {
        self.0
            .get(&origin.to_ascii_lowercase())
            .and_then(|files| files.get(name))
            .copied()
            .unwrap_or(0)
    }

    /// 这张表的指纹：空表没有，别的是读好的样子的 SHA-256。记进 `stats.json`，表换了照它看出来。
    #[must_use]
    pub fn fingerprint(&self) -> Option<String> {
        if self.0.values().all(BTreeMap::is_empty) {
            return None;
        }
        let text = serde_json::to_vec(&self.0).unwrap_or_default();
        Some(
            Sha256::digest(&text)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        )
    }
}
