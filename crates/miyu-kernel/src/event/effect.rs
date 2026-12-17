//! 效果（`internal/designs/10-自带软件.md` 第五节、`03-事件模型.md` 第三节，施工 4-6 上）：随 `tool.result` 记进
//! 日志，给内核和头看，不发给模型。diff、撤销、改之前的核对、压缩后的工作集都照它们算。
//!
//! 认识的六种读成对应的类型；不认识的（第三方的工具报来的）整块原样留着，内核不解读。`job.started` 是派出去一个
//! 任务的记录（施工 7-1，`agents.md`）：派它的那次调用本身就在历史里，不另记事件。`job.messaged` 是给子代理留了言的
//! 记录（施工 7-7）：它欠一份回报。`peer.watch` 是订了「空了告诉我」的记录（施工 C-1，`cross-session.md`）：账本照它算在
//! 等哪几个会话。`todo.written` 是换上的整份待办（施工 D-3）：有效历史照它算当前的清单；原来写它的 `todowrite` 2026-12-09
//! 撤掉了，现在只有旧日志里的和扩展的工具结果报的。`package.state` 是
//! 工具结果带上的包的会话状态（施工 TW-1）：有效历史照每个包最近一份算。

use serde::{Deserialize, Deserializer, Serialize};

use crate::id::{ContentHash, JobId, SessionId};
use crate::raw::{self, RawJson};
use crate::text_enum::text_enum;

/// 一样效果，照 `kind` 分。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind")]
pub enum Effect {
    /// 读了一个文件。
    #[serde(rename = "file.read")]
    FileRead(FileRead),
    /// 改了一个文件：新建、覆盖、编辑。
    #[serde(rename = "file.changed")]
    FileChanged(FileChanged),
    /// 把一个文件移进了回收站。
    #[serde(rename = "file.trashed")]
    FileTrashed(FileTrashed),
    /// 派出去一个任务：后台命令，或者子代理（施工 7-1）。
    #[serde(rename = "job.started")]
    JobStarted(JobStarted),
    /// 给自己派的一个子代理留了言（施工 7-7）：它欠一份回报。
    #[serde(rename = "job.messaged")]
    JobMessaged(JobMessaged),
    /// 订了别的会话的「空了告诉我」（施工 C-1）。
    #[serde(rename = "peer.watch")]
    PeerWatch(PeerWatch),
    /// 换上了一整份待办（施工 D-3）。
    #[serde(rename = "todo.written")]
    TodoWritten(TodoWritten),
    /// 给人看了一个文件（施工 D-5，`internal/blueprint/tools/show.md`）。
    #[serde(rename = "file.shown")]
    FileShown(FileShown),
    /// 工具结果顺手带上的包的会话状态（施工 TW-1，设计 46）。
    #[serde(rename = "package.state")]
    PackageState(crate::event::PackageState),
    /// 不认识的种类：整块原样留着，写出去还是原样。
    #[serde(untagged)]
    Unknown(RawJson),
}

/// `file.read`：读了一个文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRead {
    /// 换成真实位置以后的绝对路径。
    pub path: String,
    /// 读了第几行到第几行：从 1 数起，含两头。一行都没显示的（空文件、过了结尾）没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<[u64; 2]>,
    /// 读的时候整份文件的内容哈希，读了一段的也是整份的：改之前照它核对。
    pub hash: ContentHash,
    /// 读的是开着的技能的 `SKILL.md`：技能的名字（施工 X-10 下，`10-自带软件.md` 第五节「用过的技能」）。执行器照开着的技能
    /// 文件夹认，压后照它重建（`compaction.md` 第九条）。别的文件没有，不写，字节和以前一样。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// 读技能的那一刻，这个技能给人看的名字，照语言（`zh`、`en`……，同 `SKILL.md` 的 `display_name`；施工 9-8 五补）：头的
    /// 时间线照它写「使用技能 · …」，卸了包、改了名字，历史照旧。没写显示名的技能、别的文件没有，不写，字节和以前一样。
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub display_name: std::collections::BTreeMap<String, String>,
}

/// `file.changed`：改了一个文件。这里是改前改后的内容的哈希；小的另把原文写在 `before_text`、`after_text` 里，
/// 别的存成了 blob（施工 V-18，`03-事件模型.md` E4）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChanged {
    /// 换成真实位置以后的绝对路径。
    pub path: String,
    /// 改前的内容。新建的没有，写成 `null`。
    #[serde(default)]
    pub before: Option<ContentHash>,
    /// 改后的内容。
    pub after: ContentHash,
    /// 改前的原文（施工 V-18）：UTF-8、不长过执行器的上限的才写，这时它没存 blob。内核不读它，有效历史收下时去掉
    /// （[`crate::history::History::append`]）；读的一方要先核对它的哈希。没写的不写这一格，字节和以前一样。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_text: Option<String>,
    /// 改后的原文，同 [`FileChanged::before_text`]。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_text: Option<String>,
    /// 改前、改后有一边长过 [`DIFF_MOST_BYTES`]，那一边只记了哈希、没存 blob（施工 AUD-9，内存审计 M-6）：差异算不了，看的时候说
    /// 太大。内核不读它。没有的不写这一格，字节和以前一样；以前的日志里没有这一格，照存了 blob 读。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub too_big: bool,
}

/// 改了的文件一边最多多少字节还算差异、还存下来（施工 AUD-9，内存审计 M-6）：1 MiB。算差异的一方（`view.detail`）超过它的
/// 不算，存 blob 的一方超过它的就不存：撤销自施工 U-1 起不改回文件，存下来的只给看差异用，一份 4.8 MB 的文件改两百次，原来
/// 要存 927 MB 谁也用不上的 blob。
pub const DIFF_MOST_BYTES: u64 = 1 << 20;

/// `file.trashed`：把一个文件移进了回收站（施工 4-6 下才有工具报它）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTrashed {
    /// 移走之前的位置：换成真实位置以后的绝对路径。
    pub path: String,
    /// 回收站里的位置：各平台自己的写法，撤销时照它移回来。
    pub trash: String,
}

/// `file.shown`：`show` 给人看了一个文件（施工 D-5，设计 `35-展示.md`）。施工 SW-1 起不存内容：只记真实路径、大小、修改时间，
/// 本机的头照路径读，远程的头经 `session.shown` 读、核心读之前照大小和修改时间核对。头照这几格选怎么显示，同一个 `path` 再来
/// 一条换掉那一张。内核不读它。以前记的多一格 `blob`：不认（不拒多的格），读得进，写出去没有。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileShown {
    /// 换成真实位置以后的绝对路径。
    pub path: String,
    /// 文件名：真实位置的最后一段。
    pub name: String,
    /// 认出来的媒体类型。
    pub media_type: String,
    /// 展示那一刻的字节数。
    pub size: u64,
    /// 展示那一刻的修改时间，精确到毫秒（施工 SW-1）。施工 SW-1 起都有；以前记的没有，核对不了。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<crate::time::Timestamp>,
    /// 她写的标题；没写的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 代码、文本照后缀认出的语言（Markdown 代码块的写法）；认不出的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// 图片的宽，像素；别的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// 图片的高，像素；别的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
}

/// `job.started`：派出去一个任务（`agents.md`「对外的样子」）。编号整份日志里不重复、`agent` 带会话、`command` 不带，
/// 由账本查（`kernel/history.md`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobStarted {
    /// 任务编号：一个会话里从 1 数起，后台命令和子代理共用一串，不回收；子会话派的带上它在父会话里的编号（`j2.1`，施工
    /// 7-1 补）。
    pub job: JobId,
    /// 派的是什么。
    pub what: JobKind,
    /// 调用时给的 `description`，头显示用。
    pub title: String,
    /// 子代理的会话；后台命令没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionId>,
    /// 前台跑的子代理（施工 T-1 下）：后台运行关着的会话派的，派它的那一步等它报回来，回报不叫醒。内核记结果时照策略填；
    /// 后台的、以前的日志不写。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub foreground: bool,
    /// fork 子代理（施工 A-F 补，`agents.md`「一补、fork 子代理」）：从父会话这一轮派它的那一步分叉出来的。头照它换图标；
    /// 普通子代理、后台命令、以前的日志不写。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fork: bool,
}

/// `job.messaged`：给自己派的子代理留了言（施工 7-7，`agents.md` 第六条）。子代理收到父会话的留言就欠一份回报，父会话
/// 照它等：派了孙代理的子会话，给孙代理留了言、孙代理还没报的，先不向上回报（`agents.md` 第二条第 2 条）。账本查它对得上
/// 这个会话派的一个子代理（`kernel/history.md`）。发给父会话的留言不报它：父会话不欠谁的。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobMessaged {
    /// 留言给了哪个子代理：它的任务编号。
    pub job: JobId,
}

/// `peer.watch`：`send_message` 订了「空了告诉我」，那次调用报一条（施工 C-1，`cross-session.md`「效果 peer.watch」）。
/// 这就是订的记录，不另记事件：账本照它算在等哪几个会话、从带着这次调用的那条回复的时刻算起（施工 FX-6）；订的不是这个会话自己，也由账本查
/// （`kernel/history.md`）。被等的那一边不记。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerWatch {
    /// 被等的会话的整个编号。
    pub session: SessionId,
}

/// `todo.written`：换上的整份待办（施工 D-3，`internal/blueprint/kernel/events-bodies.md`）。原来写它的 `todowrite` 2026-12-09
/// 撤掉了，留着给旧日志照读、给扩展的工具结果报。全部做完的清空，是空列表。
/// 有效历史照最近一份没撤掉的算当前的清单（`history/todos.rs`），交给头、压缩时写进检查点。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoWritten {
    /// 照先后的每一项。
    pub todos: Vec<Todo>,
    /// 因为全部做完而清空的（施工 D-3 补）：清空前那一份，每一项都做完了。头照它让人看到最后一项打勾。别的写法是空的，不写。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<Todo>,
}

/// 待办的一项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    /// 一句话：要做的事。
    pub content: String,
    /// 做到哪了。
    pub status: TodoStatus,
}

text_enum!(
    /// 待办一项做到哪了（施工 D-3）。不认识的是新版本才有的，原样留着。
    TodoStatus {
        /// 还没开始。
        Pending = "pending",
        /// 正在做。
        InProgress = "in_progress",
        /// 做完了。
        Completed = "completed",
    }
);

text_enum!(
    /// 派出去的任务是什么。不认识的是新版本才有的，账本不查它带不带会话，两种回报都对不上它。
    JobKind {
        /// 后台命令：`shell` 的 `run_in_background`。
        Command = "command",
        /// 子代理：一个子会话。
        Agent = "agent",
    }
);

impl<'de> Deserialize<'de> for Effect {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        raw::read_tagged(
            d,
            "kind",
            |kind, json| {
                Some(match kind {
                    "file.read" => raw::parse(json).map(Effect::FileRead),
                    "file.changed" => raw::parse(json).map(Effect::FileChanged),
                    "file.trashed" => raw::parse(json).map(Effect::FileTrashed),
                    "job.started" => raw::parse(json).map(Effect::JobStarted),
                    "job.messaged" => raw::parse(json).map(Effect::JobMessaged),
                    "peer.watch" => raw::parse(json).map(Effect::PeerWatch),
                    "todo.written" => raw::parse(json).map(Effect::TodoWritten),
                    "file.shown" => raw::parse(json).map(Effect::FileShown),
                    "package.state" => raw::parse(json).map(Effect::PackageState),
                    _ => return None,
                })
            },
            Effect::Unknown,
        )
    }
}

#[cfg(test)]
mod tests;
