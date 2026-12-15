//! 两种回报的写法装进快照（施工 7-2，`internal/blueprint/kernel/request.md`「回报」）：`resources/core/jobs/` 下的十一份原文，
//! 人停的那一句（施工 7-2 补），子代理的留言的标签（施工 7-7）。以前造的快照里没有，读成没有：那些会话派不出任务，也就
//! 没有回报。

use std::collections::BTreeMap;

use miyu_assemble::JobTexts as Rendered;
use miyu_kernel::template::Template;
use serde::{Deserialize, Serialize};

use miyu_kernel::session::{NestedLimits, Reports};

use crate::snapshot::{BuildError, Snapshot};

/// 派生的深度上限（策略数据 `jobs.depth` 的出厂值，`agents.md`「对外的样子」，施工 7-5）：主会话是第 0 层，它派的子代理
/// 是第 1 层，子代理派的孙代理是第 2 层，往下最多到第 5 层（2026-09-29 项目主人定子代理能派孙代理，2026-12-06 定上限 5，施工
/// AG-D5）。到了上限的会话，造会话时工具面里不给 `subagent`。
pub const DEPTH: u32 = 5;

/// 子会话回报的正文最多几个字（策略数据 `jobs.report_chars` 的出厂值，`agents.md`「对外的样子」，施工 7-6）：多了留头尾
/// 各一半。
pub const REPORT_CHARS: u64 = 30_000;

/// 一个父级（前台的调用、后台的任务）下面同时过链、在跑的嵌套调用最多几个（策略数据 `jobs.nested_per_parent` 的出厂值，施工 M-1，
/// 设计 `39-脚本调工具.md` 第四节第 5 条）。
pub const NESTED_PER_PARENT: u32 = 8;

/// 整个会话同时过链、在跑的嵌套调用最多几个（策略数据 `jobs.nested_per_session` 的出厂值，施工 M-1）：几个后台脚本一起跑，不把
/// 搜索的额度打满。
pub const NESTED_PER_SESSION: u32 = 16;

/// 任务用的数（`agents.md`「对外的样子」的策略数据，施工 7-6）：造会话时冻结在快照里。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobNumbers {
    /// 子会话回报的正文最多几个字。
    pub report_chars: u64,
    /// 一个父级下面同时过链、在跑的嵌套调用最多几个（施工 M-1）。以前造的快照里没有，读成出厂的数；没有的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_per_parent: Option<u32>,
    /// 整个会话同时过链、在跑的嵌套调用最多几个（施工 M-1）。同上。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_per_session: Option<u32>,
}

/// 出厂的任务用的数。
pub(crate) const JOB_NUMBERS: JobNumbers = JobNumbers {
    report_chars: REPORT_CHARS,
    nested_per_parent: Some(NESTED_PER_PARENT),
    nested_per_session: Some(NESTED_PER_SESSION),
};

/// 两种回报的写法（`jobs/` 下，文件名是下划线换成 `-` 的同名 `.txt`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobTexts {
    /// 后台命令结束的标签：`job`、`title`、`reason`。
    pub command_open: String,
    /// 退出码：`code`。
    pub command_exit: String,
    /// 被信号杀掉：`signal`。
    pub command_signal: String,
    /// 用时：`ms`。
    pub command_duration: String,
    /// 输出有多少字、怎么看：`chars`。
    pub command_output: String,
    /// 收尾。
    pub command_close: String,
    /// 子代理的回报的标签：`job`、`title`、`reason`。
    pub subagent_open: String,
    /// 人插过话。
    pub subagent_person: String,
    /// 正文截过。
    pub subagent_truncated: String,
    /// 一个字都没说。
    pub subagent_silent: String,
    /// 收尾。
    pub subagent_close: String,
    /// 子会话回报的正文截在中间的那一行：`count`（施工 7-6，内核截正文时用，不交给组装器）。以前造的快照里没有，读成
    /// 空的；空的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subagent_omitted: String,
    /// 人停的那一句（施工 7-2 补，`kernel/request.md`「回报」第 3、4 条）：两种回报共用。以前造的快照里没有，读成空的：
    /// 人停的回报照原来的写；空的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stopped_by_user: String,
    /// 子代理发给父会话的留言的标签：`job`、`title`（施工 7-7）。以前造的快照里没有，读成空的：留言照原样放，不加标签；
    /// 空的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subagent_message_open: String,
    /// 留言的标签的收尾（施工 7-7）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subagent_message_close: String,
    /// 后台命令的输出整段带上时的开头（施工 7-13）。以前造的快照里没有，读成空的：照原来只写有多少字、怎么看；空的不写，旧
    /// 快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command_tail: String,
    /// 只带最后一段时的开头：`shown`、`chars`（施工 7-13）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command_tail_cut: String,
    /// 子会话里人直接说的话的标签（施工 PM-1）：和父会话写的交代分开。以前造的快照里没有，读成空的：照原样放；空的不写，
    /// 旧快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub user_message_open: String,
    /// 它的收尾（施工 PM-1）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub user_message_close: String,
    /// 监视的命令出的一批行的标签：`job`、`title`（施工 MN-1 上）。以前造的快照里没有，读成空的；空的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lines_open: String,
    /// 它的收尾（施工 MN-1 上）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lines_close: String,
    /// 人用 `!` 跑的命令的标签：`reason`（施工 SH-1 上）。以前造的快照里没有，读成空的；空的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shell_open: String,
    /// 那一行命令：`command`（施工 SH-1 上）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shell_command: String,
    /// 它的收尾（施工 SH-1 上）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shell_close: String,
    /// 子代理的回报末尾写还有谁在跑：`jobs`，是一个一个照 `subagent_running_job` 写好、用逗号接起来的（施工 SA-1，#91）。
    /// 以前造的快照里没有，读成空的：父会话不记、回报照原来的写；空的不写，旧快照的字节不变。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subagent_running: String,
    /// 还在跑的一个：`job`、`title`（施工 SA-1）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subagent_running_job: String,
    /// 没有别的子代理在跑（施工 SA-1）。以前造的快照里没有，读成空的。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subagent_none_running: String,
}

impl JobTexts {
    /// 交给组装器的样子：带字段的几份读成模板，拿各自的字段试换一次。
    ///
    /// # Errors
    ///
    /// 哪一份模板坏了，或者要了别的字段。
    pub(crate) fn rendered(&self) -> Result<Rendered, BuildError> {
        let tag = ["job", "title", "reason"];
        Ok(Rendered {
            command_open: template(&self.command_open, &tag)?,
            command_exit: template(&self.command_exit, &["code"])?,
            command_signal: template(&self.command_signal, &["signal"])?,
            command_duration: template(&self.command_duration, &["ms"])?,
            command_output: template(&self.command_output, &["chars"])?,
            command_close: self.command_close.clone(),
            subagent_open: template(&self.subagent_open, &tag)?,
            subagent_person: self.subagent_person.clone(),
            subagent_truncated: self.subagent_truncated.clone(),
            subagent_silent: self.subagent_silent.clone(),
            subagent_close: self.subagent_close.clone(),
            stopped_by_user: self.stopped_by_user.clone(),
            subagent_message_open: template(&self.subagent_message_open, &["job", "title"])?,
            subagent_message_close: self.subagent_message_close.clone(),
            command_tail: self.command_tail.clone(),
            command_tail_cut: template(&self.command_tail_cut, &["shown", "chars"])?,
            user_message_open: self.user_message_open.clone(),
            user_message_close: self.user_message_close.clone(),
            lines_open: template(&self.lines_open, &["job", "title"])?,
            lines_close: self.lines_close.clone(),
            shell_open: template(&self.shell_open, &["reason"])?,
            shell_command: template(&self.shell_command, &["command"])?,
            shell_close: self.shell_close.clone(),
            subagent_running: template(&self.subagent_running, &["jobs"])?,
            subagent_running_job: template(&self.subagent_running_job, &["job", "title"])?,
            subagent_none_running: self.subagent_none_running.clone(),
        })
    }

    /// 写还在跑的那几份字都在（施工 SA-1）：父会话这时才记回报那一刻还有谁在跑，少一份的整句不写。
    pub(crate) fn tells_others(&self) -> bool {
        ![
            &self.subagent_running,
            &self.subagent_running_job,
            &self.subagent_none_running,
        ]
        .iter()
        .any(|text| text.is_empty())
    }
}

/// 读一份模板，拿 `fields` 里的每个字段试换一次。
pub(crate) fn template(source: &str, fields: &[&str]) -> Result<Template, BuildError> {
    let bad = |error| BuildError::Texts {
        which: "job report texts",
        error,
    };
    let template = Template::parse(source).map_err(bad)?;
    let trial: BTreeMap<&str, &str> = fields.iter().map(|field| (*field, "")).collect();
    template.render(&trial).map_err(bad)?;
    Ok(template)
}

impl Snapshot {
    /// 子会话回报的正文怎么截（施工 7-6）：快照里的数，以前造的没有照出厂的；截在中间的那一行，以前造的没有是空的。
    /// 嵌套调用的两道上限（施工 M-1）：快照里没写的照出厂的数。
    pub(crate) fn nested_limits(&self) -> NestedLimits {
        let jobs = self.jobs.unwrap_or(JOB_NUMBERS);
        let wide = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
        NestedLimits {
            per_parent: wide(jobs.nested_per_parent.unwrap_or(NESTED_PER_PARENT)),
            per_session: wide(jobs.nested_per_session.unwrap_or(NESTED_PER_SESSION)),
        }
    }

    /// 回报的截法和记不记回报那一刻还有谁在跑（施工 7-6、SA-1）：截法见上；三份写还在跑的字都在的快照才记
    /// （[`JobTexts::tells_others`]），以前造的不记。
    ///
    /// # Errors
    ///
    /// 截在中间的那一行坏了，或者要了 `count` 以外的字段。
    pub(crate) fn reports(&self) -> Result<Reports, BuildError> {
        let chars = self.jobs.map_or(REPORT_CHARS, |jobs| jobs.report_chars);
        let omitted = self
            .core
            .jobs
            .as_ref()
            .map_or("", |jobs| jobs.subagent_omitted.as_str());
        let others = self.core.jobs.as_ref().is_some_and(JobTexts::tells_others);
        Ok(Reports {
            chars: usize::try_from(chars).unwrap_or(usize::MAX),
            omitted: template(omitted, &["count"])?,
            others,
        })
    }
}

#[cfg(test)]
mod tests;
