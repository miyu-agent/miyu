//! 核心自己的两块常量事实（施工 SF-1，项目主人 2026-12-12 定：system 只留人格那一侧的字，核心的规则、说明走事实）：
//!
//! - `host`：本机是什么系统、跑在哪个 harness 的哪一版（原来 system 里核心的几行的后两句）。一个会话里不会变，不并进每十分钟
//!   重发的 `env`。
//! - `permission_rule`：`<permission>` 那一块怎么读、每一级能做什么（原来 system 里核心的几行的第一句）。不塞进 `<permission>`
//!   那两份模板：那两份按级别比、要带上一级，这一块只比原文。
//!
//! 原文由拼快照的一步算好、照开关取舍（`miyu-policy` 的 `with_core_lines`），冻结在快照上；内核在每个边界照环境那一块的规矩
//! 比：有效历史里内核记的同类最近一块逐字节相同的不注入。首次带，换了快照内容变了才追加，压缩、清空、撤掉带着它的那一轮以后
//! 重带。比的只认内核记的（`by` 是内核、类别对得上）：人的正文、模块注入的同名类别都不算。以前造的快照没有这两块。

use super::{FactTemplates, kind, unseen};
use crate::event::ContextInjected;
use crate::history::History;
use crate::origin::By;

/// 本机和 harness 那一块的类别名。
pub const HOST: &str = "host";

/// 权限规则那一块的类别名。
pub const PERMISSION_RULE: &str = "permission_rule";

/// 两块的原文，拼好的；没有的不注入。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Statics {
    host: Option<String>,
    permission_rule: Option<String>,
}

impl FactTemplates {
    /// 带上两块常量事实的原文（施工 SF-1）：`None`、空的不注入。造策略时交进来，冻结在会话上。
    #[must_use]
    pub fn with_statics(
        mut self,
        host: Option<String>,
        permission_rule: Option<String>,
    ) -> FactTemplates {
        let kept = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
        self.statics = Statics {
            host: kept(host),
            permission_rule: kept(permission_rule),
        };
        self
    }

    /// 这个边界上本机和 harness 那一块该不该注入：有原文、和最近一块不一样的才注入。
    pub(super) fn host_due(&self, history: &History) -> Option<ContextInjected> {
        due(history, HOST, self.statics.host.as_ref()?)
    }

    /// 这个边界上权限规则那一块该不该注入：同上。
    pub(super) fn rule_due(&self, history: &History) -> Option<ContextInjected> {
        due(
            history,
            PERMISSION_RULE,
            self.statics.permission_rule.as_ref()?,
        )
    }
}

/// `name` 这一类的原文 `text`，和有效历史里内核记的同类最近一块不一样的。
fn due(history: &History, name: &str, text: &str) -> Option<ContextInjected> {
    let fact = ContextInjected {
        refs: Vec::new(),
        after: false,
        kind: kind(name),
        text: text.to_string(),
    };
    unseen(history, &By::Kernel, &fact).then_some(fact)
}
