//! 发给会话的命令（`02-内核.md` 第三节）：意图、回答、打断时排着的怎么办。施工 9-7 上从 `input.rs` 挪出来（那一份到了 500 行）。

use crate::block::Block;
use crate::event::{
    Body, ChildReported, ContextInjected, Decision, DreamEnded, Level, Response, TypedCommand,
    VenueDelivered, VenueMessage, VenueRecalled,
};
use crate::id::EventKind;
use crate::id::{CallId, Seq, TurnId};
use crate::raw::RawJson;

/// 发给会话的意图（`02-内核.md` 第三节）。结局只有两种：被接受并产生事件，或被拒绝并附原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `session.send`：发一条消息。会话空闲时，还会开一个回合。
    Send {
        /// 消息的内容块。
        blocks: Vec<Block>,
        /// 急着插话：这一步还没跑的工具跳过，这句话马上进下一步（`02-内核.md` 第六节
        /// 「打断和急着插话」）。
        urgent: bool,
        /// 通讯平台上的一条消息（施工 O-13 上）：原样记进 `message.user`。旁听的只记下，不开回合，回合进行中也不排进这一轮。
        /// 装箱（施工 QT-1）：场所的格多了引用的内容以后，这一种比别的种类大出一截（clippy 的 `large_enum_variant`）。
        venue: Option<Box<VenueMessage>>,
    },
    /// `session.send {shell: true}`：人在头的输入框里用 `!` 打的一条命令（施工 SH-1 上，设计 57）。照发一条消息走，记成写了
    /// `shell` 的 `message.user`，她听到它的那一刻跑（`shell.rs`）。只收人说的：别的拒绝 `shell_not_allowed`（协议那一层先挡）。
    Shell {
        /// 命令行，原样。
        text: String,
        /// 同 `Send` 的。
        urgent: bool,
    },
    /// `session.respond`：照已经记下的几条旁听消息开一轮（施工 O-14 上，`internal/blueprint/chat.md` 第七条第 3 条第 1 项）。
    /// 不新记消息；`facts` 原样记成 `context.injected`，排在触发前面。
    Respond {
        /// 开这一轮的那几条的序号：都要是这个会话里旁听的 `message.user`、没当过触发的。
        to: Vec<Seq>,
        /// 几块事实，`by` 是发命令的一方。
        facts: Vec<ContextInjected>,
        /// 这一轮每次请求接在最末尾的一句（施工 RT-1，[`crate::request::Request::tail`]）：并进正在跑的一轮的，换掉那一轮的；
        /// 没有的不动。
        tail: Option<String>,
        /// 桥担保 `to` 那几条都是直接叫她的（施工 SEC-9）：不是判官判出来的、不是看一眼捎上的。没写的这一轮（并进来的这几条）
        /// 不算有可信的人叫（`trust.rs`）。
        direct: bool,
    },
    /// `session.note`：记几块事实，不开回合（施工 O-14 补，`note.rs`）：`facts` 原样记成 `context.injected`，`by` 是发命令的
    /// 一方。正在跑一轮的带这一轮的回合编号，不打断、不叫醒；空闲的不带。
    Note {
        /// 几块事实，至少一块。
        facts: Vec<ContextInjected>,
    },
    /// `events.append`：记一条不带回合编号的事件（施工 O-13 上），任何时候都收，不开回合、不打断。
    Append {
        /// 记哪一条：只有这几种经得了这条路。
        event: Appended,
    },
    /// `session.set_permission_level`：开关只读，或者改常用的那一级，改哪样写哪样
    /// （`02-内核.md` 第六节「权限级别怎么切」）。
    SetPermission {
        /// 常用的那一级；不改就没有。
        level: Option<Level>,
        /// 只读开关；不改就没有。
        read_only: Option<bool>,
    },
    /// `session.configure` 的 `persona`、`preset`：换人格、预设（施工 P-13），`recast.rs`。先单开一轮压缩，下一个回合开始时换。
    Recast {
        /// 换成的人格：没有是不换，`Some(None)` 是无人格。协议那一头查过在不在。
        persona: Option<Option<String>>,
        /// 换成的预设：没有是不换。
        preset: Option<String>,
    },
    /// `session.configure`：换模型（施工 8-10），`configure.rs`。下一个回合开始时生效；和现在的一样的不记。
    Configure {
        /// 换成的引用：模型或 `@池`，协议那一头已经查过。内核只存字，不解读。空的是回到跟着 `models.chat`（施工 8-10 再补，
        /// 接入通讯平台要的：会话不再钉着哪一个，每一轮照这时的配置）。
        model: String,
    },
    /// `session.configure` 的 `effort`：换会话的思考强度（施工 SM-1，设计 51），`configure.rs`。下一个回合开始时生效；和现在
    /// 的一样的不记。
    SetEffort {
        /// 换成的一档，规整过的名字，协议那一头照会话这时的模型的档位查过；`None` 是回到跟着配置。
        level: Option<String>,
    },
    /// `session.configure` 的 `context`、`/context`：换会话的上下文上限（施工 CTX-1，设计 68），`configure.rs`。下一次请求起
    /// 生效；和现在的一样的不记。
    SetContext {
        /// 上限，token 数，协议那一头照压缩线查过不太小；`None` 是去掉。
        tokens: Option<u64>,
    },
    /// `session.configure`、`session.create` 的 `vision`：钉会话的看图模型（施工 VM-1，`models.md`「怎么走」第十三条第 4 条），
    /// `configure.rs`。下一个回合开始时生效；和现在的一样的不记。
    SetVision {
        /// 钉成的引用：模型或 `@池`，协议那一头已经照这时的配置查过。内核只存字，不解读。`None` 是去掉，回到跟着
        /// `models.vision`。
        vision: Option<String>,
    },
    /// `session.configure`、`session.create` 的 `compaction_line`：钉会话的压缩触发线（施工 CT-1，`compaction.md` 第二条第 2 条），
    /// `configure.rs`。下一个回合开始时会话那一层照它换策略快照里的数；和现在的一样的不记。
    SetCompactionLine {
        /// 窗口的百分之几，协议那一头照 `compaction.line` 的范围查过。`None` 是去掉，回到跟着 `compaction.line`。
        percent: Option<u64>,
    },
    /// `venue.session` 找回场所会话时报的 `voice_max_ms`：换场所一段语音的上限（施工 VM-2，`voice.rs`）。当场生效；和现在的
    /// 一样的不记。
    SetVoiceLimit {
        /// 毫秒，正整数，协议那一头查过。
        ms: u64,
    },
    /// `venue.session`、`session.configure` 报的 `sandbox`：换场所会话的沙盒开关（施工 SEC-10，`sandbox.rs`）。当场生效，已经交给
    /// 链的调用不追溯；和现在的一样的不记。
    SetSandbox {
        /// `false` 是关掉沙盒：每一轮不管谁叫的都照会话的级别跑；`true` 是开回来。只有关起来的会话、接这个平台的桥写得了，
        /// 协议那一头查过。
        on: bool,
    },
    /// `session.set_meta`：改标题、置顶，改哪样写哪样（施工 3-8 三补，`meta.rs`）。
    SetMeta {
        /// 新的标题，照 `session.meta_changed` 的写法：空的是去掉标题；不改就没有。去掉前后空白、量长短是协议端点的事
        /// （`internal/blueprint/protocol.md` 的 `session.set_meta`），内核照原样比、照原样记。
        title: Option<String>,
        /// 置顶还是取消置顶；不改就没有。
        pinned: Option<bool>,
        /// 移进哪个项目，空的是移出来；不改就没有（施工 H-2）。项目在不在、这个会话能不能进项目是协议端点的事。
        project: Option<String>,
    },
    /// `session.retitle`：照现在的对话重起一次标题（施工 TT-1，`title.rs`）：走自动起标题的那一条路，人起过名的也盖掉。
    /// 收下就回，不等模型。
    Retitle,
    /// `session.set_workspace`：换会话在哪个目录干活（施工 9-7 上，`workspace.rs`）。协议那一头判过太不太宽、换成了实际用的；
    /// 和现在一样的不记。
    SetWorkspace {
        /// 新的工作目录。
        cwd: String,
        /// 新的加进来的目录；不换就没有。
        dirs: Option<Vec<String>>,
    },
    /// 斜杠命令模板展开成的一句（施工 X-14 上，`internal/blueprint/slash.md`「模板」第 4 条）：照 `session.send` 发（闲着开一轮，
    /// 正忙的排队，不急着插话），`message.user` 带上人敲的那一行。
    Typed {
        /// 展开的那段，成一块文字。
        blocks: Vec<Block>,
        /// 人敲的那一条命令。
        command: TypedCommand,
    },
    /// 人敲 `/loop` 的第一次（施工 FX-14，`internal/blueprint/kernel/session.md`「定时交进来的话」第 3 条）：核心的唤醒表交，
    /// `by` 是 `schedule`，记下的同 `Send` 交的一样。人亲手敲命令同人发一句话：还能恢复撤销也由它开一轮，开轮清掉撤销。
    /// `by` 不是 `schedule` 的照 `Send`。
    Kickoff {
        /// 那一行存着的话，成一块文字。
        blocks: Vec<Block>,
        /// 人敲的那一行（施工 FX-15）：记进 `message.user` 的 `command`，头照它显示，撤销照人说的话拿走。核心记不得的没有。
        command: Option<TypedCommand>,
    },
    /// 记下人用了一个斜杠命令（施工 O-6，`command.run`）：命令本身已经照它自己的编号执行了，这一条只记 `command.ran`。
    Ran {
        /// 人打的原文。
        text: String,
        /// 执行了哪个命令的正名。
        command: String,
    },
    /// `session.interrupt`：打断正在进行的回合。
    Interrupt {
        /// 排着队的消息怎么办（`02-内核.md` 第六节「排队的消息」）。
        queued: Queued,
    },
    /// `session.withdraw`：不打断，退回一条排着队、她还没听到的消息（施工 Q-W，`02-内核.md` 第六节「排队的消息」）。
    Withdraw {
        /// 哪一条（`message.user` 的序号）；不写的退回最新的一条。
        message: Option<Seq>,
    },
    /// `session.answer`：回答一次权限确认，或者一组题（`02-内核.md` 第六节「确认怎么走」第 3 条、
    /// 「提问怎么走」第 3 条）。
    Answer {
        /// 回答的是哪一次调用的请求或者题目。
        call_id: CallId,
        /// 回答。
        answer: Answer,
    },
    /// `session.revert`：从这一轮起撤销，它和它以后的全撤（`02-内核.md` 第六节「撤销与恢复」）。
    Revert {
        /// 从哪一轮起。不写的，撤还在有效历史里的最后一轮（施工 4-7 下）。
        turn: Option<TurnId>,
    },
    /// `session.unrevert`：恢复最近一次撤销，在下一轮开始、压缩之前。
    Unrevert,
    /// `session.redo`：重做最后一轮（`internal/blueprint/kernel/history.md`「重做」，施工 4-7 再补）：撤掉它，把开它的那几句
    /// 人的话再发一次，开新的一轮。最后一轮不是人的话开的、一轮都没有的，拒绝，`not_redoable`。
    Redo {
        /// 开这一轮的那一句里的字换成这几块（原来的文字块全换掉，空的是不要字）；`None` 是字照原来的。
        text: Option<Vec<Block>>,
        /// 开这一轮的那一句里的附件换成这几块（原来文字以外的块全换掉，空的是不要附件）；`None` 是附件照原来的。两样都是
        /// `None` 的原样重发。
        attachments: Option<Vec<Block>>,
    },
    /// `session.compact`：手动压缩，空闲时才收，单开一轮只做压缩（`compaction.md` 第七条，施工 6-8）。
    Compact {
        /// 人附的要求，原样；`None` 是没附。只有空白的也当没附。
        instructions: Option<String>,
    },
    /// `session.clear`：清空上下文，空闲时才收，单开一轮压成一个空的检查点，不请求模型（`compaction.md` 第十四条，
    /// 施工 6-8 补）。
    Clear,
    /// `/todo clear`：清掉待办（施工 D-3 再补，`internal/blueprint/kernel/session.md`「待办」）。回合进行中照收；没有待办的拒绝，
    /// `nothing_to_clear`。收下的记一条 `todos.cleared`，落了盘回应。
    ClearTodos,
    /// `session.set_state`：包的程序直接换上它在这个会话里的一份状态（施工 TW-1，设计 46）。回合进行中、空闲时都收，不开回合；
    /// 记一条 `package.state`（回合进行中的带上这个回合），落了盘回应。
    SetState(crate::event::PackageState),
    /// `session.recap`：要一句回顾（施工 3-8 四补，`internal/blueprint/kernel/session.md`「回顾」）。有回合在进行时照收，照这一刻
    /// 落了盘的有效历史；不开回合、不进她的上下文。
    Recap,
    /// 子会话交来的回报（施工 7-2，`agents.md` 第二条第 5 条）：子会话的执行器经端口交，发命令的一方就是子会话。记一条
    /// `child.reported`，不带回合编号。对不上一个还会报的子代理的，拒绝，`unknown_job`。
    Report(ChildReported),
    /// 被等的会话交来的「空了」（施工 C-6，`internal/blueprint/cross-session.md` 第六条第 6、7 款）：发命令的一方就是它。这边
    /// 在等它的，记一条 `peer.idle`（`idle`），不带回合编号，照回报的规矩叫不叫醒她；不在等的拒绝，`unknown_watch`。
    PeerIdle {
        /// 它最近结束的那一轮最后一条有字的回复的第一行，被等的那一边截好的；一个字都没说的没有。
        status: Option<String>,
    },
    /// 改长期目标（施工 X-7，`internal/blueprint/goal.md`，`session/goal.rs`）：`/goal` 命令、`goal` 工具、到了轮数上限都走它。
    /// 合的记一条 `goal.*`，不合的拒。
    Goal(GoalChange),
    /// 整理会话跑完了一趟（施工 DR-1，设计 `41-整理会话.md`）：只有核心以记忆模块的名义发给它开的整理会话。记一条
    /// `dream.ended`，不带回合编号；回合进行中照收，封存了照收。
    EndDream(DreamEnded),
}

/// 长期目标怎么改（施工 X-7）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoalChange {
    /// 设一个：原文、轮数上限（不写的不限）。
    Set {
        /// 原文。
        text: String,
        /// 轮数上限。
        limit: Option<std::num::NonZeroU32>,
    },
    /// 改原文、上限：写改完的整份。
    Change {
        /// 改完的原文。
        text: String,
        /// 改完的上限；不限的没有。
        limit: Option<std::num::NonZeroU32>,
    },
    /// 停下。
    Pause,
    /// 接着跑。
    Resume,
    /// 结束：结局、卡在哪。
    End {
        /// 结局。
        outcome: crate::event::GoalOutcome,
        /// 卡在哪：卡住的才写。
        reason: Option<String>,
    },
}

/// 一次回答：回答确认的，或者回答一组题的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// 回答确认。
    Approval {
        /// 选了哪一项。
        decision: Decision,
        /// 拒绝的理由；只有拒绝能带，空的当没写。
        reason: Option<String>,
        /// 拒绝时附的图、文件（施工 Q-A）；只有拒绝能带。
        attachments: Vec<crate::block::Block>,
        /// 回答的是脚本里调的哪一件（施工 M-7 上，序号）；没写的，这次调用自己没在等确认就答它下面正在问的那一件。
        nested: Option<u32>,
    },
    /// 回答一组题：照题目的先后，每道题选了哪几项、自己写了什么。
    Questions(Vec<Response>),
}

/// 打断时，排着队的消息怎么办。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queued {
    /// 接着发：打断以后马上开一轮，由最后一条触发。
    Send,
    /// 退回：撤回来，交还给头，放回输入框。
    Return,
    /// 留着（施工 O-6，`/stop` 全停）：不撤回，也不接着开一轮；照样在历史里，下一句话开的那一轮看得到。
    Keep,
}

/// `events.append` 记的一条（施工 O-13 上，`internal/blueprint/chat.md` 第七条第 3 条）：扩展自己命名空间的，或者核心认得的两种场所
/// 的事件。别的种类经不了这条路：内核自己的事件只由内核记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Appended {
    /// `ext.` 开头的：原样留着，不渲染。
    Ext(ExtEvent),
    /// `venue.recalled`。
    Recalled(VenueRecalled),
    /// `venue.delivered`。
    Delivered(VenueDelivered),
}

impl Appended {
    /// 记成事件的那一份。
    pub(crate) fn into_body(self) -> Body {
        match self {
            Appended::Ext(ext) => Body::Unknown {
                kind: ext.kind,
                body: ext.body,
            },
            Appended::Recalled(recalled) => Body::VenueRecalled(recalled),
            Appended::Delivered(delivered) => Body::VenueDelivered(Box::new(delivered)),
        }
    }
}

/// 一条 `ext.` 开头的事件：种类和原样的 `body`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtEvent {
    kind: EventKind,
    body: RawJson,
}

impl ExtEvent {
    /// 种类 `kind`、内容 `body` 的一条；种类不是 `ext.` 开头、不合种类的写法的没有。
    pub fn new(kind: &str, body: serde_json::Value) -> Option<ExtEvent> {
        if !kind.starts_with("ext.") {
            return None;
        }
        let kind = EventKind::parse(kind).ok()?;
        let body = serde_json::from_str(&body.to_string()).ok()?;
        Some(ExtEvent { kind, body })
    }
}
