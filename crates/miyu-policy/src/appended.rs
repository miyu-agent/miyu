//! 扩展放在系统提示词尾部的那几段（施工 X-20，`internal/designs/34-表情包.md` 第五节第 5 条）：扩展经 `system.append` 交来，每个包
//! 一段，原文照抄（外壳、转义扩展自己做），照包的编号排，接在整段 system 的最后，记进快照。只插不改人格原文。

use std::collections::BTreeMap;

use crate::Snapshot;
use crate::compose::system;

/// 一段最多几个字。
pub const APPEND_MAX: usize = 4000;

/// MCP 服务的说明那一段的键的开头（施工 X-39）：键是 `mcp:<服务名>`，包的编号里没有 `:`，撞不上扩展放的。
pub const MCP_KEY: &str = "mcp:";

/// 键 `key` 是 MCP 服务的说明那一段。
pub fn is_mcp(key: &str) -> bool {
    key.starts_with(MCP_KEY)
}

impl Snapshot {
    /// 带上扩展放的那几段（施工 X-20）：键是包的编号，照编号排、块间空一行，接在最后（[`Snapshot::with_style_lock`] 以后）；
    /// 记进快照。没有的 system 一字不变。`layout` 2 起（施工 SF-2）MCP 服务的说明那几段只记进快照、不进 system，走事实 `mcp`
    /// （`statics.rs`）；扩展放的照旧拼。
    #[must_use]
    pub fn with_appended(mut self, appended: BTreeMap<String, String>) -> Snapshot {
        let kept = self.layout < crate::compose::PERSONA_ONLY;
        for (key, text) in &appended {
            if kept || !is_mcp(key) {
                self.system = system(&[&self.system, text]);
            }
        }
        self.appended = appended;
        self
    }
}

#[cfg(test)]
mod tests;
