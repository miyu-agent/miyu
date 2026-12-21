//! 投影里的几个小类型（施工 X-45 补从 `projector.rs` 挪出来：那一份到了行数上限）。

use miyu_kernel::event::{CallError, Usage};
use miyu_kernel::id::TurnId;
use miyu_kernel::time::Timestamp;

use crate::entry::EntryId;
use crate::status::Speed;

/// 在跑的这一轮。
pub(super) struct Running {
    pub(super) id: TurnId,
    pub(super) started: Timestamp,
    pub(super) usage: Option<Usage>,
    /// 这一轮每次主请求的速度加起来（施工 SP-1）。
    pub(super) speed: Option<Speed>,
    pub(super) level: Option<String>,
    pub(super) failure: Option<CallError>,
    /// 没有触发的那一轮：手动压缩、清空，不另起收尾。
    pub(super) manual: bool,
    /// 这一轮她出过字、做过事。
    pub(super) spoke: bool,
    /// 开这一轮的那句话是谁说的、那条请求的编号（施工 SD-1）：语音条目照它带，头照它定放不放。
    pub(super) asked: (
        Option<miyu_kernel::origin::By>,
        Option<miyu_kernel::id::CommandId>,
    ),
}

/// 这次请求的一块。
#[derive(Debug, Clone)]
pub(super) enum Block {
    /// 正文：出了字才有条目。
    Text(Option<EntryId>),
    /// 思考：出了字才有条目。
    Thought {
        /// 它的条目。
        entry: Option<EntryId>,
        /// 是摘要（施工 THS-1）：在字以前来，先记着，开条目时写上。
        summary: bool,
    },
    /// 调工具：开始就有条目。
    Tool(EntryId),
    /// 供应商侧工具（施工 HT-3）：开始就有条目，不等 `tool.result`。
    Hosted(EntryId),
}

/// 一件后台任务派出去时的样子。
#[derive(Debug, Clone)]
pub(super) struct Job {
    pub(super) what: miyu_kernel::event::JobKind,
    pub(super) title: String,
    pub(super) command: Option<String>,
}
