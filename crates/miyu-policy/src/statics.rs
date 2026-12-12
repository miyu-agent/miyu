//! 快照交给内核的常量事实（施工 SF-1，`miyu_kernel::facts::Statics`）：`layout` 是 1 起的快照里，核心的几行、几段说明不进
//! system，原文记在快照里（`core.facts` 的 `host`、`permission_rule`、`clicall`、`show`、`hosted`，快照的 `skills`、
//! `knowledge`），造策略时照这里排好交给内核。以前造的（`layout` 0）一块都没有。
//!
//! 几段说明的先后：脚本调工具、show、供应商侧工具、技能目录、知识库目录（项目主人 2026-12-12 定），排在 `host` 后面、环境前面。
//! 关了以后说的那一句在 `core.facts.off`（`core/facts/off/`）；技能目录照原来尾巴上的写法，变了的包 `<skills-changed>`，
//! 关了的是外壳里的 `skills/none.txt`。
//!
//! `layout` 2 起（施工 SF-2）：场所说明（`core.facts.venue`）、「关于你」（快照的 `profile`）排在最前，照预设的 `env-venue`、
//! `env-profile` 开关，关了不说；MCP 服务的说明（快照 `appended` 里键是 `mcp:` 开头的那几段，照服务名排、一段一行）排在知识库
//! 目录后面，一段都没有了说 `off/mcp.txt`。

use miyu_kernel::facts::{Note, Statics};
use serde::{Deserialize, Serialize};

use crate::Snapshot;
use crate::appended::is_mcp;
use crate::compose::PERSONA_ONLY;
use crate::shown::Shown;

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
    /// MCP 服务的说明一段都没有了（`off/mcp.txt`，施工 SF-2）：`layout` 2 起的快照才有，1 的没有、不写，字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mcp: String,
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
        let mut notes = vec![
            note("clicall", facts.clicall.as_ref(), off.clicall.clone()),
            note("show", facts.show.as_ref(), off.show.clone()),
            note("hosted", facts.hosted.as_ref(), off.hosted.clone()),
            skills,
            note("knowledge", self.knowledge.as_ref(), off.knowledge.clone()),
        ];
        if self.layout < PERSONA_ONLY {
            return Statics {
                host: facts.host.clone(),
                permission_rule: facts.permission_rule.clone(),
                notes,
                lead: Vec::new(),
            };
        }
        let shown = Shown::of(self.preset.as_ref());
        notes.push(note("mcp", self.mcp().as_ref(), off.mcp.clone()));
        let venue = facts.venue.as_ref().filter(|_| shown.venue);
        let profile = self.profile.as_ref().filter(|_| shown.profile);
        Statics {
            host: facts.host.clone(),
            permission_rule: facts.permission_rule.clone(),
            notes,
            lead: vec![
                note("venue", venue, String::new()),
                note("profile", profile, String::new()),
            ],
        }
    }

    /// MCP 服务的说明拼成的一块（施工 SF-2）：快照 `appended` 里键是 `mcp:` 开头的那几段，照键（服务名）排，一段一行；一段
    /// 都没有的没有。
    fn mcp(&self) -> Option<String> {
        let blocks: Vec<&str> = self
            .appended
            .iter()
            .filter(|(key, _)| is_mcp(key))
            .map(|(_, text)| text.trim_end())
            .collect();
        (!blocks.is_empty()).then(|| blocks.join("\n"))
    }
}

#[cfg(test)]
mod tests;
