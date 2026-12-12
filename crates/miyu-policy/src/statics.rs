//! 快照交给内核的常量事实（施工 SF-1，`miyu_kernel::facts::Statics`）：`layout` 是 1 起的快照里，核心的几行、几段说明不进
//! system，原文记在快照里（`core.facts` 的 `host`、`permission_rule`、`clicall`、`show`、`hosted`，快照的 `skills`、
//! `knowledge`），造策略时照这里排好交给内核。以前造的（`layout` 0）一块都没有。
//!
//! 几段说明的先后：脚本调工具、show、供应商侧工具、技能目录、知识库目录（项目主人 2026-12-12 定），排在 `host` 后面、环境前面。
//! 关了以后说的那一句在 `core.facts.off`（`core/facts/off/`）；技能目录照原来尾巴上的写法，变了的包 `<skills-changed>`，
//! 关了的是外壳里的 `skills/none.txt`。

use miyu_kernel::facts::{Note, Statics};
use serde::{Deserialize, Serialize};

use crate::Snapshot;

/// 几段说明关了以后说的那一句，和技能目录变了的外壳（`core/facts/off/`、`core/skills/`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffTexts {
    /// 脚本调工具关了（`off/clicall.txt`）。
    pub clicall: String,
    /// show 关了（`off/show.txt`）。
    pub show: String,
    /// 供应商侧工具关了（`off/hosted.txt`）。
    pub hosted: String,
    /// 知识库关了（`off/knowledge.txt`）。
    pub knowledge: String,
    /// 技能目录变了的外壳头（`skills/changed-open.txt`）。
    pub skills_open: String,
    /// 外壳尾（`skills/changed-close.txt`）。
    pub skills_close: String,
    /// 一个技能都不开了（`skills/none.txt`），装进外壳说。
    pub skills_none: String,
}

impl Snapshot {
    /// 交给内核的常量事实：`layout` 是 0 的没有。
    pub(crate) fn statics(&self) -> Statics {
        if self.layout == 0 {
            return Statics::default();
        }
        let facts = &self.core.facts;
        let off = facts.off.clone().unwrap_or_default();
        // 每块去掉末尾空白、以一个换行结尾，同别的事实。
        let note = |kind: &str, text: Option<&String>, off: String| Note {
            kind: kind.to_string(),
            text: text.map(|text| format!("{}\n", text.trim_end())),
            off: (!off.trim().is_empty()).then_some(off),
            changed: None,
        };
        let skills = Note {
            changed: Some((off.skills_open.clone(), off.skills_close.clone())),
            ..note(
                "skills",
                self.skills.as_ref(),
                format!(
                    "{}{}\n{}",
                    off.skills_open,
                    off.skills_none.trim_end(),
                    off.skills_close
                ),
            )
        };
        Statics {
            host: facts.host.clone(),
            permission_rule: facts.permission_rule.clone(),
            notes: vec![
                note("clicall", facts.clicall.as_ref(), off.clicall.clone()),
                note("show", facts.show.as_ref(), off.show.clone()),
                note("hosted", facts.hosted.as_ref(), off.hosted.clone()),
                skills,
                note("knowledge", self.knowledge.as_ref(), off.knowledge.clone()),
            ],
        }
    }
}

#[cfg(test)]
mod tests;
