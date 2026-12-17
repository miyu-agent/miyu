//! 核心自己的常量事实（施工 SF-1，项目主人 2026-12-12 定：system 只留人格那一侧的字，核心的规则、说明走事实）：
//!
//! - `host`：本机是什么系统、跑在哪个 harness 的哪一版（原来 system 里核心的几行的后两句）。一个会话里不会变，不并进每十分钟
//!   重发的 `env`。
//! - `permission_rule`：`<permission>` 那一块怎么读、每一级能做什么（原来 system 里核心的几行的第一句）。不塞进 `<permission>`
//!   那两份模板：那两份按级别比、要带上一级，这一块只比原文。
//! - 几段说明（[`Note`]，施工 SF-1 第二步）：脚本调工具、show、供应商侧工具、技能目录、知识库目录，原来在 system 里；施工 SF-2
//!   起还有 MCP 服务的说明（`mcp`）。
//! - 排在最前的几块（[`Statics::lead`]，施工 SF-2）：场所说明（`venue`）、「关于你」（`profile`），原来在 system 里紧跟人设。
//!
//! 原文由拼快照的一步算好、照开关和工具面取舍（`miyu-policy` 的 `Snapshot::policy`），冻结在快照上，变了是换快照；内核在每个边界、
//! 换快照的那一刻照环境那一块的规矩比：有效历史里内核记的同类最近一块逐字节相同的不注入。首次带，内容变了才追加，压缩、清空、
//! 撤掉带着它的那一轮以后重带。说明从有变无的，最近一块不是「关闭」那一句的，注入那一句。比的只认内核记的（`by` 是内核、类别
//! 对得上）：人的正文、模块注入的同名类别都不算。以前造的快照没有这几块。

use super::{FactTemplates, kind, latest, unseen};
use crate::event::ContextInjected;
use crate::history::History;
use crate::origin::By;

/// 本机和 harness 那一块的类别名。
pub const HOST: &str = "host";

/// 权限规则那一块的类别名。
pub const PERMISSION_RULE: &str = "permission_rule";

/// 几块常量事实的原文，拼好的；没有的不注入。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Statics {
    /// 本机和 harness。
    pub host: Option<String>,
    /// 权限规则。
    pub permission_rule: Option<String>,
    /// 几段说明，照注入的先后：排在 `host` 后面、环境前面。
    pub notes: Vec<Note>,
    /// 排在 `host` 前面的几块（施工 SF-2）：场所说明、「关于你」，照注入的先后，规矩同 [`Statics::notes`]。
    pub lead: Vec<Note>,
}

/// 一段说明（施工 SF-1 第二步）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// 类别名，合 [`crate::id::FactKind`] 的写法。
    pub kind: String,
    /// 这时的原文；关了的（工具面上没有了、预设关了）没有。
    pub text: Option<String>,
    /// 关了以后说的那一句；没有的不说。
    pub off: Option<String>,
    /// 变了以后再说时包的开头、收尾（技能目录的 `<skills-changed>`）：`开头 + 原文去掉末尾空白 + 换行 + 收尾`。没有的照原文说。
    pub changed: Option<(String, String)>,
}

impl Note {
    /// 有上一块、内容变了时说的那一块。
    fn changed_text(&self, text: &str) -> String {
        match &self.changed {
            Some((open, close)) => format!("{open}{}\n{close}", text.trim_end()),
            None => text.to_string(),
        }
    }

    /// 这个边界上该说的：最近一块是 `last`。
    fn due(&self, last: Option<&str>) -> Option<String> {
        match (self.text.as_deref(), last) {
            (Some(text), None) => Some(text.to_string()),
            (Some(text), Some(last)) => {
                let changed = self.changed_text(text);
                (last != text && last != changed).then_some(changed)
            }
            (None, Some(last)) => self.off.clone().filter(|off| off != last),
            (None, None) => None,
        }
    }
}

impl FactTemplates {
    /// 带上常量事实的原文（施工 SF-1）：`None`、空的不注入。造策略时交进来，冻结在会话上。
    #[must_use]
    pub fn with_statics(mut self, statics: Statics) -> FactTemplates {
        let kept = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        let notes = |notes: Vec<Note>| -> Vec<Note> {
            notes
                .into_iter()
                .map(|note| Note {
                    text: kept(note.text),
                    ..note
                })
                .collect()
        };
        self.statics = Statics {
            host: kept(statics.host),
            permission_rule: kept(statics.permission_rule),
            notes: notes(statics.notes),
            lead: notes(statics.lead),
        };
        self
    }

    /// 排在环境前面的那几块：场所说明和「关于你」、本机和 harness、几段说明，照先后，该注入的。
    pub(super) fn leading_due(&self, history: &History) -> Vec<ContextInjected> {
        let host = self
            .statics
            .host
            .as_ref()
            .and_then(|text| due(history, HOST, text));
        let notes = |notes: &'_ [Note]| -> Vec<ContextInjected> {
            notes
                .iter()
                .filter_map(|note| {
                    let kind = kind(&note.kind);
                    note.due(latest(history, &By::Kernel, &kind))
                        .map(|text| fact(kind, text))
                })
                .collect()
        };
        let mut facts = notes(&self.statics.lead);
        facts.extend(host);
        facts.extend(notes(&self.statics.notes));
        facts
    }

    /// 这个边界上权限规则那一块该不该注入：有原文、和最近一块不一样的才注入。
    pub(super) fn rule_due(&self, history: &History) -> Option<ContextInjected> {
        due(
            history,
            PERMISSION_RULE,
            self.statics.permission_rule.as_ref()?,
        )
    }

    /// 换快照那一刻（施工 SF-1）：常量事实里该注入的，照先后（场所说明和「关于你」、本机和 harness、几段说明、权限规则）。
    /// 安静的没有。
    pub fn statics_due(&self, history: &History) -> Vec<ContextInjected> {
        if self.quiet {
            return Vec::new();
        }
        let mut facts = self.leading_due(history);
        facts.extend(self.rule_due(history));
        facts
    }

    /// 新会话的第一个边界上会带的常量事实（预估 token 用，施工 SF-1）：照先后，有原文的每块一份。
    pub fn statics(&self) -> Vec<ContextInjected> {
        self.statics_due(&History::default())
    }
}

/// 内核注入的一块：类别、原文，别的格都是空的。
pub(super) fn fact(kind: crate::id::FactKind, text: String) -> ContextInjected {
    ContextInjected {
        refs: Vec::new(),
        after: false,
        kind,
        text,
        keep: false,
    }
}

/// `name` 这一类的原文 `text`，和有效历史里内核记的同类最近一块不一样的。
fn due(history: &History, name: &str, text: &str) -> Option<ContextInjected> {
    let fact = fact(kind(name), text.to_string());
    unseen(history, &By::Kernel, &fact).then_some(fact)
}
