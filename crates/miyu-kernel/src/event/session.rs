//! 会话的事件（`internal/designs/03-事件模型.md` 第三节「会话与回合的事件怎么写」）。

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::id::{ContentHash, Seq, SessionId, TurnId, VenueId};

/// `session.created`：会话创建。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCreated {
    /// 会话所在的场所，例如 `local`、一个群 `qq:group:123456`。
    pub venue: VenueId,
    /// 策略快照（03 E5）。
    pub policy: ContentHash,
    /// 开始时的权限。
    pub permission: Permission,
    /// 一次性的：`miyu ask` 开的，`--continue`、`miyu undo` 不写会话时接的是最新的这种（`22-命令行.md` O2，
    /// 施工 3-9 下）。会话列表里折叠随终端界面那一步。不是一次性的不写。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub oneshot: bool,
    /// 开会话时实际干活的目录，人看到的那种写法（施工 4-9 再补三上）：还没开过回合的会话，核心重启以后照它载入。
    /// 之前的日志没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// 父会话：派它的那个会话（施工 7-1，`agents.md`）。主会话没有；子会话不写 `oneshot`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<SessionId>,
    /// 第几层：父会话的加一，主会话是第 0 层、不写。和 `parent` 同有同无、至少是 1，由账本查（`kernel/history.md`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    /// 默认工作区用哪个会话的（施工 5-14，`11-权限与沙盒.md` 第四节「默认工作区每个会话一个」）：子会话、分叉出来的照父会话、
    /// 来源会话的那一个（它自己也是照别人的，就照它照的那个），一路追到主会话。主会话用自己的，不写；以前的日志没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_from: Option<SessionId>,
    /// 会话用哪个模型（施工 8-8，`models.md`「事件」）：造会话时解析好的引用，模型 `<供应商>/<模型>` 或池 `@<池>`（施工 8-8
    /// 造的可能是挡位换成的那时的值）。协议造的照 `session.create` 的 `model`，没写的照那时的 `models.chat`；子会话的照
    /// `subagent` 的 `pool`（施工 8-8 补；8-8 是 `tier`），没写的照父会话那时的。那时连 `models.chat` 都没配的不写；以前的日志没有这一格，照没有读。内核只记不解读，
    /// 引用怎么认在 `miyu-models`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// 会话用哪个人格（施工 P-1 下）：人格的编号，造会话时钉上，之后不换（`16-人格与预设.md` Y5）。头照它显示用的是谁；
    /// 拼请求照快照，不看它。以前的日志没有这一格，照没有读。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    /// 会话用哪个预设（施工 P-2 上）：预设的编号，造会话时钉上，之后不换（Y5）。头照它显示用的是哪个；这一步预设还不改变
    /// 请求。以前的日志没有这一格，照没有读。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// 明着选了无工具（施工 P-16 下，`16-人格与预设.md`）：这个会话一件工具都不给，`preset` 是空的。和以前没记预设的（不筛）
    /// 分开。没选的不写，以前的日志没有这一格，照没选读。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_tools: bool,
    /// 从哪个会话的第几条分叉出来的（施工 C-8 上，`session/fork.md`）：历史引用那个会话到 `upto` 为止的有效历史，这一条的
    /// 序号是 `upto` 的下一个。不是分叉出来的不写；以前的日志没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forked: Option<Forked>,
    /// 这个会话的场所显示得了图片吗（施工 X-25，`venues.md`「`venue.session`」）：造的时候场所说的，之后不变；显示不了的，
    /// 清单写了 `needs = ["images"]` 的包整包当没开。显示得了的不写，以前的日志没有这一格，照显示得了读。
    #[serde(default = "shows_images", skip_serializing_if = "Clone::clone")]
    pub images: bool,
    /// 整理会话（施工 D-1 上，设计 `41-整理会话.md` DS1）：记忆模块为一趟整理开的会话，哪一间的、怎么来的。不是的不写，以前的
    /// 日志没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dream: Option<Dream>,
    /// 从哪开的（施工 8-33 四补，2026-10-21 项目主人：会话列表里分得出终端集成开的）：`session.terminal` 开的写 `terminal`，
    /// 别的不写，以前的日志没有这一格。照原样存字：以后多了别的来源，旧核心照样读得了。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// 自动起标题（施工 O-43，2026-10-21 项目主人：场所会话的标题没人看得到，白花一次请求）：`false` 的这个会话不自动起，人照旧
    /// 改得了。起的不写，以前的日志没有这一格，照起读。
    #[serde(default = "titled", skip_serializing_if = "Clone::clone")]
    pub titles: bool,
    /// 外部身份的会话（施工 SU-4 中：场所会话都在主人名下以后，关不关照这一格认）：群、陌生人的私聊关起来，只碰得到自己的
    /// 工作区。不关的不写。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confined: bool,
    /// 这个场所一段语音至多多长，毫秒（施工 SD-1，`venues.md`「`venue.session`」）：桥造场所会话时报的；找回时报的不一样，
    /// 另记一条带 `voice_max_ms` 的 `session.policy_changed`（施工 VM-2）。这个会话的 `tool.call` 带最新的，`say` 照它比。
    /// 没有上限的、本机的不写，以前的日志没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_max_ms: Option<u64>,
    /// 这个场所会话关不关沙盒（施工 SEC-10，2026-12-03 项目主人定，`venues.md`「`venue.session`」）：`false` 是桥报了关掉沙盒，
    /// 关起来的会话里每一轮不管谁叫的都照会话的级别跑（`kernel/session.md`「这一轮谁叫的」）；后来桥报的不一样，另记一条带
    /// `sandbox` 的 `session.policy_changed`。照开的（沙盒照旧）不写，以前的日志没有这一格，照开读。只有关起来的会话写得了
    /// `false`。
    #[serde(default = "sandboxed", skip_serializing_if = "Clone::clone")]
    pub sandbox: bool,
}

/// 没写 `sandbox` 的会话沙盒照开（施工 SEC-10）。
fn sandboxed() -> bool {
    true
}

/// 整理会话是哪一间的记忆、怎么来的（设计 41 DS1）：人格那一间写 `persona`；`session` 是以前会话那一间写的（施工 FH-1 去掉了，留着认老日志，新的不写）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dream {
    /// 人格那一间：人格的编号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    /// 以前会话那一间写的会话编号；施工 FH-1 起不写，读老日志时认得。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionId>,
    /// 人叫的（`/dream`、`memory.dream`、`miyu memory dream`）；后台自己合的不写。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub manual: bool,
    /// 人在哪个会话里叫的（`/dream`）：那个会话的 `/stop` 照它叫停这一趟。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<SessionId>,
}

/// 没写 `titles` 的会话自动起标题（施工 O-43）。
fn titled() -> bool {
    true
}

/// 没写 `images` 的会话显示得了图片（施工 X-25）。
fn shows_images() -> bool {
    true
}

/// 分叉的来源（施工 C-8 上）：父会话、分叉点。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forked {
    /// 从哪个会话分叉。
    pub from: SessionId,
    /// 那个会话的第几条为止（含）。
    pub upto: Seq,
    /// 跑完几轮封存（施工 C-8 下）：接着开的一轮不另算。不封存的不写。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seal_after: Option<NonZeroU32>,
    /// 分叉点在这一轮当中（fork 子代理，施工 A-F 上）：底子停在这一轮派它的那条 `message.assistant` 上，子会话头几条给那一步的
    /// 每个调用记占位结果、以 `forked` 收住这一轮。普通分叉不写：分叉点在一轮之外。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<TurnId>,
}

/// `session.sealed`：分叉出来的会话跑满了 `seal_after` 轮，封存了（施工 C-8 下）。之后不再开轮，改对话的命令都拒。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSealed {}

/// `session.policy_changed`：换了策略快照，或者换了权限，或者换了模型、思考强度、上下文上限、看图模型、压缩触发线、场所的
/// 语音上限、场所会话的沙盒开关，也可以一起换。谁换的看事件的 `by`：人改的是配置，内核换的是目录变了、钉着的模型没了，桥换的
/// 是场所的语音上限、沙盒开关。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyChanged {
    /// 新的策略快照，下一个回合开始时生效（`02-内核.md` K3）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<ContentHash>,
    /// 新的权限：收紧当场生效，放宽下一步生效（`11-权限与沙盒.md` 第二节）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<Permission>,
    /// 换成的模型引用（施工 8-10，`models.md`「事件」）：模型 `<供应商>/<模型>` 或池 `@<池>`（施工 8-8 补以前，挡位在协议
    /// 那一头已经换成了它的值）。人换的 `by` 是人；钉着的没了、内核退回默认的 `by` 是内核，带着 `replaced`。下一个回合开始时生效，撤掉的回合里
    /// 的也算。以前的日志没有这一格。内核只记不解读。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// 钉着的引用没了、内核退回默认时写（施工 8-10）：原来那个。只和 `model` 一起出现（账本查）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced: Option<String>,
    /// 要换成的人格（施工 P-13，`16-人格与预设.md` Y5）：编号，空的是无人格。下一个回合开始时会话那一层照它重拼快照；内核只记
    /// 不解读。以前的日志没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    /// 要换成的预设（施工 P-13）：编号，空的是无工具（施工 P-16 下，同人格的空的是无人格）。同上。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// 会话的思考强度换了（施工 SM-1，设计 51，`models.md`「事件」）：人换的，`by` 是人，下一个回合开始时生效，撤掉的回合里
    /// 的也算（照 `model`）。内核只记不解读。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    /// 会话的上下文上限换了（施工 CTX-1，设计 68 第四节）：人换的，`by` 是人，下一次请求起生效，撤掉的回合里的也算（照
    /// `effort`）。写在最后一格，以前的日志没有这一格。内核只记，生效的窗口由执行器的路由取小的。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextCap>,
    /// 会话钉的看图模型换了（施工 VM-1，`models.md`「事件」）：写法同 `model`，模型 `<供应商>/<模型>` 或池 `@<池>`；空的是
    /// 去掉，回到跟着 `models.vision`。人换的，`by` 是人，下一个回合开始时生效，撤掉的回合里的也算（照 `model`）。写在最后
    /// 一格，以前的日志没有这一格。内核只记不解读，钉的解析不出由执行器照没转述成办，不退回、不记 `replaced`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<String>,
    /// 会话钉的压缩触发线换了（施工 CT-1，`compaction.md` 第二条第 2 条）：窗口的百分之几，`null` 是去掉、回到跟着
    /// `compaction.line`。人换的，`by` 是人，下一个回合开始时会话那一层照它换策略快照里的数，撤掉的回合里的也算（照
    /// `context`）。写在最后一格，以前的日志没有这一格。内核只记不解读，范围协议那一头查过。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compaction_line: Option<LinePin>,
    /// 换以前人设的权限（施工 PL-1）：只和 `permission` 一起出现（账本查），两格都写。头读老会话不用往前翻，就知道一页里
    /// 第一次换级别以前是哪一级。会话造的时候就有权限，所以换级别的总带着它。写在最后一格，以前的日志没有这一格，照没有读。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Permission>,
    /// 场所一段语音的上限换了，毫秒（施工 VM-2，`venues.md`「`venue.session`」）：桥找回场所会话时报的和记过的不一样（含
    /// 造的时候没报的），`by` 是那个桥的包，当场生效，撤掉的回合里的也算。只设不去：桥没报的照记过的。写在最后一格，以前的
    /// 日志没有这一格。内核只记不解读。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_max_ms: Option<u64>,
    /// 场所会话的沙盒开关换了（施工 SEC-10，`venues.md`「`venue.session`」）：桥找回会话（`venue.session`）、改会话
    /// （`session.configure`）时报的和记过的不一样，`by` 是那个桥的包。`false` 是关掉沙盒：每一轮不管谁叫的都照会话的级别跑；
    /// `true` 是开回来。当场生效：已经交给链的调用不追溯，下一次派工具起照新的；撤掉的回合里的也算。写在最后一格，以前的日志
    /// 没有这一格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<bool>,
    /// 换策略快照时请求前缀变了多少（施工 PH-2，`compaction.md` 第一条第 1 款）：内核换快照那一刻照新旧两份策略、同一段有效
    /// 历史各组装一份，前缀（工具面、system、示范对话）的本地估算差和示范对话的条数差。只和 `policy` 一起出现（账本查）。估用量
    /// 时锚照旧用，加上锚以后每次换快照的差（`estimate::anchor`）。写在最后一格，以前的日志没有这一格：锚照以前的规矩作废。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shift: Option<Shift>,
    /// 只关闭这个会话的自动压缩（施工 AC-1）。`false` 恢复跟随系统配置；没有这一格的不改。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_compaction_disabled: Option<bool>,
}

/// `session.policy_changed` 的 `shift`（施工 PH-2）：换策略快照时请求前缀变了多少，新的减旧的，可正可负。两格总是写。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shift {
    /// 前缀（工具面、system、示范对话）本地估算的差，token。
    pub tokens: i64,
    /// 示范对话的条数差：锚盖住的那一截在新请求里往后挪几条。
    pub messages: i64,
}

impl Shift {
    /// 两次的差加起来（到头的停在头上）。
    #[must_use]
    pub fn plus(self, more: Shift) -> Shift {
        Shift {
            tokens: self.tokens.saturating_add(more.tokens),
            messages: self.messages.saturating_add(more.messages),
        }
    }
}

/// `session.policy_changed` 的 `compaction_line`（施工 CT-1）：会话钉的压缩触发线换成窗口的 `percent`%，`null` 是去掉（跟着配置）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinePin {
    /// 窗口的百分之几；`null` 是去掉。总是写。
    pub percent: Option<u64>,
}

/// `session.policy_changed` 的 `context`（施工 CTX-1，设计 68）：会话的上下文上限换成 `tokens`，`null` 是去掉（照模型的窗口）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextCap {
    /// 上限，token 数；`null` 是去掉。总是写。
    pub tokens: Option<u64>,
}

/// `session.policy_changed` 的 `effort`（施工 SM-1）：会话的那一档换成 `level`，`null` 是回到跟着配置。
///
/// 施工 8-18 记过同一格，多一个 `model`：会话给那一个模型记的一档；8-18（补）去掉了那一层，内核不再理它。那时的日志照样
/// 读得进、写回去一字不差，带 `model` 的照旧不理（[`Effort::session`]）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effort {
    /// 施工 8-18 的日志才有：那一格是给哪个模型记的。SM-1 起不写。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// 换成的一档，规整过的名字（`off`、`on`，或者目录里的档位名）；`null` 是回到跟着配置。总是写。
    pub level: Option<String>,
}

impl Effort {
    /// 会话这一层的一档（SM-1 写的）：外层 `Some` 是这一条换了会话的一档，里面 `None` 是回到跟着配置；8-18 那种带 `model` 的
    /// 是 `None`，不算。
    pub fn session(&self) -> Option<Option<&str>> {
        self.model.is_none().then_some(self.level.as_deref())
    }
}

/// `session.meta_changed`：改了哪项写哪项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaChanged {
    /// 新的标题。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 置顶还是取消置顶。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    /// 移进哪个项目（施工 H-2，设计 `38-项目.md`）：项目编号；空的是移出项目（同标题写空的是去掉）。内核只记不查项目在不在。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

/// `session.workspace_changed`：人换了会话在哪个目录干活（施工 9-7 上，`internal/blueprint/kernel/events-bodies.md`）。工作区是会话的
/// 属性：只有人明确换才变（`session.set_workspace`、`/workspace`），头每句话报的目录不再换它。`by` 是换的人；回合进行中换的带上
/// 这个回合，这一轮里照旧用原来的，下一轮开始照新的。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceChanged {
    /// 新的工作目录：协议那一头判过太不太宽、换成了实际用的，人看到的那种写法。
    pub cwd: String,
    /// 新的加进来的目录：写了的整份换掉（空的是去掉全部），没写的照旧。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dirs: Option<Vec<String>>,
}

/// `command.ran`：人用了一个斜杠命令（施工 O-6，`internal/blueprint/kernel/events-bodies.md`）。谁发的写在 `by`，`cause` 是派生的
/// 命令编号（`<那个命令>/ran`）。只给人和聊天记录看，不进她的上下文；执行了的才记，被拒的什么都不记。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRan {
    /// 人打的原文，例如 `/reset`。
    pub text: String,
    /// 执行了哪个命令，照它的名字（别名换成正名），例如 `clear`。
    pub command: String,
}

/// `todos.cleared`：人清掉了待办（施工 D-3 再补，`internal/blueprint/kernel/events-bodies.md`）。写它的 `/todo clear` 2026-12-09
/// 撤掉了，留着只为旧日志照读。谁发的写在 `by`，
/// `cause` 是那个命令；回合进行中的带上这个回合。有效历史从这一条起当前的清单是空的（`history/todos.rs`），不进她的上下文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodosCleared {}

/// `session.recapped`：一句回顾（施工 3-8 四补，`internal/blueprint/kernel/session.md`「回顾」）。头要的，推给所有订阅着的头，
/// 不进她的上下文；不带回合编号。`by` 是内核，`cause` 是要它的那个命令。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecapped {
    /// 那一句：她写的，去掉了前后空白，不是空的。
    pub text: String,
    /// 照到第几条：喂进回顾请求的最新那一条消息的序号，在这一条之前（账本查）。下一次要回顾时照到的还是它，交回这一句、
    /// 不再请求。
    pub upto: Seq,
}

/// 权限：常用的那一级，加上叠在上面的只读开关（`11-权限与沙盒.md` 第二节）。两格都写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permission {
    /// 常用的那一级：完全放开（A16 起只有这一级）。
    pub level: Level,
    /// 只读开关。开着的时候实际的级别就是只读，关掉回到常用的那一级。
    pub read_only: bool,
}

/// 常用的那一级（`11-权限与沙盒.md` A16，施工 LV-1）：只有完全放开，只读是叠在上面的开关。不认识的级别当什么，由用到它的
/// 地方决定：按最严的算。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Level {
    /// 完全放开：不进沙盒，写哪儿都行（`11-权限与沙盒.md` 第二节、A16；施工 HZ-3 起也不拦毁灭性的命令，A21）。
    Full,
    /// 不认识的取值，原样留着。
    Other(String),
}

impl Level {
    /// 在 JSON 里的写法。
    pub fn as_str(&self) -> &str {
        match self {
            Level::Full => "full",
            Level::Other(text) => text,
        }
    }
}

impl serde::Serialize for Level {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for Level {
    /// 只认 `full`；别的原样留着（[`Level::Other`]）。A16 以前的「工作区」`workspace` 不再另外读成完全放开（施工 AUD-4，
    /// 2026-11-13 项目主人定：还没发版，旧会话直接删，不留这一行）：同别的不认识的级别，按只读算。
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(d)?;
        Ok(match text.as_str() {
            "full" => Level::Full,
            _ => Level::Other(text),
        })
    }
}

#[cfg(test)]
mod tests;
