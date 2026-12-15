//! 任务的两种回报（施工 7-1，`internal/blueprint/agents.md`「对外的样子」，`03-事件模型.md` 第三节）：后台命令结束了
//! `job.reported`，子会话的回报 `child.reported`。任务开始记在派它的那次调用的效果 `job.started` 里（`effect.rs`）。
//!
//! 回报对不对得上派出去的任务、子代理还会不会再报，由账本查（`ledger/jobs.rs`）。内核记下、到了开不开一轮在
//! `session/jobs.rs`，渲染成带标签的事实在 `miyu-assemble` 的 `jobs.rs`（施工 7-2）。

use serde::{Deserialize, Serialize};

use crate::id::{ContentHash, JobId, SessionId};
use crate::text_enum::text_enum;

/// `job.reported`：后台命令结束了。哪一种 `reason` 都算结束，之后这个任务不再报。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobReported {
    /// 哪一个后台命令。
    pub job: JobId,
    /// 为什么结束。
    pub reason: JobReason,
    /// 退出码，照系统交回的原样（`ExitStatus::code()`）：带符号，Windows 上的 NTSTATUS 是负的。被信号杀掉的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// 杀掉它的信号的编号（Unix），和前台 `shell` 写的一样。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<u32>,
    /// 是她自己用 `jobs` 停的：只跟着 `stopped`，她知道自己停了，不叫醒她（`agents.md` 第三条第 3 条）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_model: bool,
    /// 从起进程到结束的毫秒数。载入时补的 `aborted` 没有：进程什么时候没的不知道。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// 整份输出存成的 blob。没存下来的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<ContentHash>,
    /// 整份输出有多少个字（Unicode 字符），和 `output` 一起有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chars: Option<u64>,
    /// 输出的最后一段（施工 7-13）：最多 2000 个字，切在行首；整份不超过的就是整份。回报照它直接带上，她不用再读一次。和
    /// `output` 一起有，空的输出、以前的日志没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail: Option<String>,
}

text_enum!(
    /// 后台命令为什么结束。
    JobReason {
        /// 自己退出了，被信号杀掉的也算。
        Exited = "exited",
        /// 被停掉了：人停的，或者她自己用 `jobs` 停的。
        Stopped = "stopped",
        /// 撤销派它的那一轮时停掉的。
        Undone = "undone",
        /// 有计划的重启停掉的。
        Restarted = "restarted",
        /// 核心崩了，进程跟着没了：载入时补（`02-内核.md` 不变量 8）。
        Aborted = "aborted",
        /// 跑到了最长时间，停掉的（施工 7-12 下，照 Claude Code：默认 30 分钟，最多 2 小时）。
        TimedOut = "timed_out",
        /// 输出超过了上限，停掉的（施工 7-12 下，照 Claude Code：5 GB）。
        TooLarge = "too_large",
        /// 监视的命令太吵，停掉的（施工 MN-1 上，设计 56 第三节第 5 条）：最近一小时记满了 120 条 `job.lines`。
        TooChatty = "too_chatty",
    }
);

/// `job.lines`：监视的后台命令（`shell` 写了 `watch`）标准输出出的一批行（施工 MN-1 上，设计 56 第四节）。`by`、`cause` 照
/// `job.reported`：起它的那次调用、那一轮的。不带回合编号，撤哪一轮都不拿走它；照回报的规矩叫醒她（`agents.md` 第三条）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobLines {
    /// 哪一个后台命令。
    pub job: JobId,
    /// 这一批的行，`\r\n` 换成了 `\n`。超过一批的上限（4000 个字）的留头尾、中间一行写省了多少个字（`Reports::cut`）。
    pub text: String,
    /// 这一批原来有几行。她忙着时合成的一条是合进来的几批加起来的。
    pub lines: u64,
    /// 截掉了多少个字（Unicode 字符），没截的是 0。
    pub omitted: u64,
}

/// `child.reported`：子会话的回报。`by` 是那个子会话。一个子代理可以报好几次：父会话留言叫醒它，它那一轮结束时再报
/// （`agents.md` 第六条）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChildReported {
    /// 哪一个子代理。
    pub job: JobId,
    /// 子会话，和派它的 `job.started` 记的一样。
    pub session: SessionId,
    /// 为什么报。
    pub reason: ChildReason,
    /// 那一轮最后的回答，超过上限的留头尾各一半；一个字都没说就结束的是空的。
    pub text: String,
    /// 正文截过。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
    /// 那一轮里人插过话，或者那一轮是人开的、里面进过父会话的留言：渲染时注明，免得父会话对不上自己派的活
    /// （`agents.md` 第二条第 4 条）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub person: bool,
    /// 不是人停的：只跟着 `stopped`。她自己用 `jobs` 停的，或者它的父会话被停下时连它一起停的（施工 7-4）；只记下，不叫醒
    /// 父会话（`agents.md` 第三条第 3 条）。人用 `job.stop` 停的是假，叫醒她。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_model: bool,
    /// 这份回报记下的那一刻，父会话派的别的子代理里还在跑的，照编号（施工 SA-1，#91）：账本的还在跑的任务里是子代理的、
    /// 派它的那一轮还在的，不含报的这一个。父会话的内核记下时填，子会话交来的这一格不算数。渲染时照它在回报那一块末尾写
    /// 还有谁在跑，空的写没有别的在跑：她不用自己数派了几个、回来几份。记下就不再变，以后的请求照原样渲染。以前的日志、
    /// 快照里没有那几份字的会话不记（`None`），渲染照原来的写。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<Vec<JobId>>,
}

text_enum!(
    /// 子会话为什么报。
    ChildReason {
        /// 那一轮结束了：走完的，出错、到了步数上限结束的也算。
        Done = "done",
        /// 被停掉了：之后不再报。
        Stopped = "stopped",
        /// 撤销父会话派它的那一轮时停掉的：之后不再报。
        Undone = "undone",
        /// 核心崩了，它那一轮没走完：载入时补。以后还能再报（`agents.md` 第八条）。
        Aborted = "aborted",
    }
);

#[cfg(test)]
mod tests;
