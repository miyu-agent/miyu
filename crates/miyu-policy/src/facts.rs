//! 事实的模板装进快照（`internal/blueprint/policy.md`「`CoreTexts`」）：`resources/core/facts/` 下的几份原文。会话编号那一份
//! （施工 1-13 再补）、切了级别以后的权限那一份（施工 2-7 补）以前造的快照里没有，读成没有、不写。施工 2-7 补从
//! `snapshot.rs` 挪出来（行数门禁）。

use std::collections::BTreeMap;

use miyu_kernel::facts::{Channels, FactTemplates, Gates};
use serde::{Deserialize, Serialize};

use crate::snapshot::BuildError;

/// 事实的模板。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactTexts {
    /// 环境（`env.txt`）。
    pub env: String,
    /// 权限级别（`permission.txt`）。
    pub permission: String,
    /// 回复没说完就断了（`reply-cut.txt`）。
    pub reply_cut: String,
    /// 会话编号（`session.txt`，施工 1-13 再补）。以前造的快照里没有，读成没有：那些会话不注入这一块；没有的不写，
    /// 旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// 切了级别以后的权限（`permission-changed.txt`，施工 2-7 补）。以前造的快照里没有，读成没有：那些会话切了照旧用
    /// `permission`；没有的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_changed: Option<String>,
    /// 回复写到了输出上限、调用没派（`output-limit.txt`，施工 3-10）。以前造的快照里没有，读成没有：那些会话不加这一句；
    /// 没有的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_limit: Option<String>,
    /// 模型那一块（`model.txt`，施工 E-M）。以前造的快照里没有，读成没有：那些会话不注入这一块；没有的不写，旧快照的字节
    /// 不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// 环境那一块只有时间、时区的写法（`env-time.txt`，施工 C-11）：预设关了工作目录时用。以前造的快照里没有，读成没有；没有的
    /// 不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_time: Option<String>,
    /// 环境那一块只有工作目录的写法（`env-cwd.txt`，施工 C-11）：预设关了时间时用。同上。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_cwd: Option<String>,
    /// 换了预设那一块（`preset-changed.txt`，施工 DM-8）。以前造的快照里没有，读成没有：那些会话换了预设不加这一块；没有的
    /// 不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset_changed: Option<String>,
    /// 这一轮的话从哪来那几句（`channel/`，施工 VN-1）：只给本机会话，场所会话拼快照时去掉。以前造的快照里没有，读成没有：那些
    /// 会话不注入这一块；没有的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<ChannelTexts>,
    /// 本机和 harness 那一块拼好的原文（施工 SF-1，`compose.rs` 的 [`crate::Snapshot::with_core_lines`]）：`layout` 是 1 起的
    /// 快照才有，照开关取舍过；以前造的、两句都不带的没有，不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// 权限规则那一块的原文（施工 SF-1，`core/permission-rule.txt` 照放）：同上，工具面空的、`env-permission` 关了的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_rule: Option<String>,
    /// 脚本调工具那一段（施工 SF-1 第二步，`core/clicall.txt`）：`layout` 1 起、工具面上有脚本里能调的工具的才有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clicall: Option<String>,
    /// show 那一段（施工 SF-1 第二步，show 包的 `system.txt`）：`layout` 1 起、工具面上有 show、`show.system_hint` 开着的才有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<String>,
    /// 供应商侧工具的说明（施工 SF-1 第二步，`core/hosted/<工具名>.txt`）：`layout` 1 起、换成了供应商侧工具的才有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosted: Option<String>,
    /// 几段说明关了以后说的那一句（施工 SF-1 第二步，[`crate::statics::OffTexts`]）：`layout` 1 起的快照才有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<crate::statics::OffTexts>,
    /// 场所说明（施工 SF-2，[`crate::Snapshot::with_venue`]）：`layout` 2 起的子会话、群会话才有，原文照放（子代理的
    /// `core/jobs/subagent-venue.txt`、群的 `core/venues/group.txt`）。以前造的拼在 system 里，没有这一格，不写，字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub venue: Option<String>,
}

/// 这一轮的话从哪来那几句的原文（施工 VN-1，`miyu_kernel::facts::Channels`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelTexts {
    /// 头的种类 → 那一句（`channel/head/<种类>.txt`）。
    pub heads: BTreeMap<String, String>,
    /// 别的头（`channel/other.txt`）。
    pub other: String,
    /// 没有人在场（`channel/nobody.txt`）。
    pub nobody: String,
}

impl FactTexts {
    /// 交给内核的样子：造的时候拿全部字段试换一次（`kernel/request.md`「事实」第 7 条）。`gates` 是预设开着的几块（施工 C-11）。
    ///
    /// # Errors
    ///
    /// 哪一份的写法坏了、要了没有的字段，说是 `fact templates`。
    pub(crate) fn templates(&self, gates: Gates) -> Result<FactTemplates, BuildError> {
        FactTemplates::new(
            &self.env,
            &self.permission,
            &self.reply_cut,
            self.session.as_deref(),
            self.permission_changed.as_deref(),
        )
        .and_then(|templates| templates.with_output_limit(self.output_limit.as_deref()))
        .and_then(|templates| templates.with_model(self.model.as_deref()))
        .and_then(|templates| templates.with_preset_changed(self.preset_changed.as_deref()))
        .map(|templates| {
            templates.with_channels(self.channel.as_ref().map(|texts| Channels {
                heads: texts.heads.clone(),
                other: texts.other.clone(),
                nobody: texts.nobody.clone(),
            }))
        })
        .and_then(|templates| {
            templates.with_gates(gates, self.env_time.as_deref(), self.env_cwd.as_deref())
        })
        .map_err(|error| BuildError::Texts {
            which: "fact templates",
            error,
        })
    }
}
