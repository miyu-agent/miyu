//! 回合的事件（`internal/designs/03-事件模型.md` 第三节「会话与回合的事件怎么写」）。

use serde::{Deserialize, Serialize};

use crate::id::{Seq, TurnId};
use crate::text_enum::text_enum;

/// `turn.started`：回合开始。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnStarted {
    /// 引起这一轮的那条事件的序号：人发来的消息、子代理的回报、后台命令结束。
    /// 是什么引起的，看那条事件的种类。人要的压缩单开的那一轮不是哪一条引起的，没有（`compaction.md` 第七条，
    /// 施工 6-8）：它只做压缩，载入时不接着干，渲染时不进上下文。以前的日志里都有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Seq>,
    /// 照记下的几条开的一轮（施工 O-13 下的 `session.respond`，施工 O-14 上）：开这一轮的那几条旁听消息，照序号排好；
    /// `trigger` 是最后一条。别的回合没有，不写。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub triggers: Vec<Seq>,
    /// 这一轮开始时会话的工作目录，照会话的环境，人看到的那种写法（施工 4-9 再补三上）。核心重启以后载入会话，
    /// 照它找回会话在哪个目录里干活：日志是真相，不另放文件。之前的日志没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// 这一轮加进来的目录，照头报的原样（施工 5-10 上）：权限策略、沙盒照它放行。没有就不写：原来的日志一个字节不变。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dirs: Vec<String>,
    /// `session.respond` 带的那一句（施工 RT-1）：这一轮每次请求都接在整份 messages 的最末尾（[`crate::request::Request::tail`]）。
    /// 只为重启以后接着跑的那一轮还带得上；渲染历史不读它，不进上下文、视图、压缩。没有的不写：原来的日志一个字节不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail: Option<String>,
}

/// `turn.joined`：照记下的几条并进正在跑的这一轮（施工 O-14 下，`session.respond` 时有回合在进行）。带这个回合的编号；
/// 下一次请求就有那几条，这一轮没再请求就结束的，接着开一轮，由它触发。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnJoined {
    /// 并进来的那几条旁听消息的序号，照序号排好。
    pub triggers: Vec<Seq>,
    /// `session.respond` 带的那一句（施工 RT-1）：换掉这一轮原来的；没带的不写，这一轮照旧带原来的。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail: Option<String>,
}

/// `turn.ended`：回合结束。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnEnded {
    /// 为什么结束。
    pub reason: EndReason,
}

text_enum!(
    /// 回合结束的原因。
    EndReason {
        /// 走完了：模型说完了，没有要执行的工具。
        Completed = "completed",
        /// 被人打断。
        Interrupted = "interrupted",
        /// 出错。细节在那一次模型请求的 `model.called` 里。
        Error = "error",
        /// 走到了步数上限。
        StepLimit = "step_limit",
        /// 核心崩了，没走完（`02-内核.md` 不变量 8）。载入时补上。
        Aborted = "aborted",
        /// 被有计划的重启打断（`02-内核.md` 第六节「载入、崩溃、重启」）。再起来时接着干。
        Restarted = "restarted",
        /// fork 子代理接过来的那一轮（施工 A-F 上）：父会话这一轮派它的那一步，子会话给每个调用记了占位结果就收住，它自己的
        /// 活另开一轮。只在 fork 子代理日志的头几条里。
        Forked = "forked",
    }
);

/// `turn.reverted`：撤销哪几个回合。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnReverted {
    /// 被撤销的回合：某一轮，和它以后还在有效历史里的每一轮，照先后（`02-内核.md` 第六节
    /// 「撤销与恢复」）。撤销以后，投影里不再有它们（`03-事件模型.md` 第七节）。
    pub turns: Vec<TurnId>,
    /// 第一轮只撤一截（施工 UN-2，`internal/blueprint/kernel/history.md`「撤到最近一句」）：第一轮里序号不小于它的事件撤掉，
    /// 前面的留着。撤整轮的不写，写出来的和以前一个字节不差。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Seq>,
    /// 只撤一截时，跟着撤掉、放回输入框的那几句人话（施工 UN-2）：第一轮中途你说的、被同一次请求一起带上的几句，照先后，
    /// 序号都比 `from` 小。撤整轮的不写。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<Seq>,
}

/// `turn.unreverted`：恢复最近一次撤销的那几轮（`02-内核.md` 第六节「撤销与恢复」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnUnreverted {
    /// 恢复的回合：照那一条 `turn.reverted` 原样写。投影里它们回到原来的位置。
    pub turns: Vec<TurnId>,
    /// 照那一条 `turn.reverted` 原样写（施工 UN-2）：撤整轮的不写。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Seq>,
    /// 照那一条 `turn.reverted` 原样写（施工 UN-2）：撤整轮的不写。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<Seq>,
}

/// 一次撤销（恢复）管到的范围：撤销、恢复两种事件照它认哪些事件跟着撤（施工 UN-2）。读撤销的各处都照
/// [`Span::covers`] 判，不各写一套。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span<'a> {
    /// 撤的几轮，照先后。
    pub turns: &'a [TurnId],
    /// 第一轮从第几条起撤；撤整轮的没有。
    pub from: Option<Seq>,
    /// 第一轮里跟着撤的几句人话。
    pub messages: &'a [Seq],
}

impl Span<'_> {
    /// 回合编号是 `turn`、序号是 `seq` 的那一条跟着撤：在撤的几轮里（第一轮只撤一截的，序号不小于 `from`），或者是跟着撤的
    /// 那几句人话。工具结果照它自己的序号判就对：留着的回复的调用，结果都在 `from` 以前（内核发请求前等齐了结果）。
    #[must_use]
    pub fn covers(&self, turn: Option<TurnId>, seq: Seq) -> bool {
        let Some(turn) = turn.filter(|turn| self.turns.contains(turn)) else {
            return false;
        };
        match self.from {
            Some(from) if self.turns.first() == Some(&turn) => {
                seq >= from || self.messages.contains(&seq)
            }
            _ => true,
        }
    }

    /// 第一轮只撤一截。
    #[must_use]
    pub fn partial(&self) -> bool {
        self.from.is_some()
    }
}

impl TurnReverted {
    /// 撤整轮：从 `turns` 的第一轮起，每一轮整轮撤。
    #[must_use]
    pub fn whole(turns: Vec<TurnId>) -> TurnReverted {
        TurnReverted {
            turns,
            from: None,
            messages: Vec::new(),
        }
    }

    /// 它管到的范围。
    #[must_use]
    pub fn span(&self) -> Span<'_> {
        Span {
            turns: &self.turns,
            from: self.from,
            messages: &self.messages,
        }
    }

    /// 恢复它的那一条照原样写的样子。
    #[must_use]
    pub fn undone(&self) -> TurnUnreverted {
        TurnUnreverted {
            turns: self.turns.clone(),
            from: self.from,
            messages: self.messages.clone(),
        }
    }
}

impl TurnUnreverted {
    /// 它管到的范围：和恢复的那一次撤销一样。
    #[must_use]
    pub fn span(&self) -> Span<'_> {
        Span {
            turns: &self.turns,
            from: self.from,
            messages: &self.messages,
        }
    }
}

#[cfg(test)]
mod tests;
