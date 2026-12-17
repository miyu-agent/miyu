//! 造子会话、给别的会话发命令的端口（`internal/blueprint/agents.md`「在哪」，施工 7-5）：会话表在协议端点（`miyu-endpoint`），
//! 比会话 actor 高一层，所以端口在这里定义、由会话表造会话和载入时交进来（`00-设计理念.md` 第四节「依赖与接口的规矩」：
//! 下层定义窄接口，上层实现）。执行器派子代理时经它造子会话、把交代送进去（`crate::agents`）；子会话经它向上回报
//! （`crate::report`），父会话载入以后经它叫起还没回报的子会话（施工 7-6）。
//!
//! 测试里自己造的会话没有它：`agent` 照派不了出错。`jobs` 停子代理、读它在做什么也经它（施工 7-4）。`sessions` 列主会话也经它
//! （施工 C-3，`crate::sessions`）。`send_message` 发给别的会话、认它是不是没人看着的一次性会话也经它（施工 C-5，
//! `crate::messages`）。订「空了告诉我」也经它（施工 C-6，`crate::peers`）：会话表把「谁在等」交给被等的那个会话的 actor，
//! 被等的那一边空下来，照样经它把通知交给等的那个会话（命令 `PeerIdle`）。

use std::future::Future;
use std::pin::Pin;

use miyu_kernel::event::Permission;
use miyu_kernel::id::{CallId, CommandId, SessionId, VenueId};
use miyu_kernel::ledger::PeerWatching;
use miyu_kernel::origin::By;
use miyu_kernel::session::{Command, Outcome};
use miyu_tool::{Advised, Log, MainSession, NotAdvised, Stop};

use crate::jobs::Peek;

/// 造子会话、给别的会话发命令。原因是英文的一句，执行器记进运行日志，不给她看。
pub trait SessionPort: Send + Sync {
    /// 会话 `session` 在会话列表里的那一项变了（施工 9-5，`protocol.md`「会话列表的推送」）：造了、改名置顶、一轮开始、
    /// 空下来。只报「变了」，那一项由会话表照索引算。默认什么都不做。
    fn listing(&self, _session: SessionId) {}

    /// 会话 `session` 的任务表变了：派出、了结（施工 9-8 补下修）。只报一声给会话树重量，会话列表那一项不变。默认什么都
    /// 不做。
    fn moved(&self, _session: SessionId) {}

    /// 会话 `session` 有没有能恢复的撤销变了（施工 FX-13）：撤了、恢复了、撤了以后开过回合。核心照它放掉等这个会话撤回处理
    /// 的循环、再挑一遍（`schedules.md` 第三节第 9 条）。只报「变了」，现在是什么看 `Handle::restorable`。默认什么都不做。
    fn restorable(&self, _session: SessionId) {}

    /// 封存了的会话 `session` 没事了、退得下了（施工 V-51，`session/actor.md`「退下」）：会话表照它当场问一次退不退，不等
    /// 隔一阵问的那一遍。只报一声：可能是在会话表的锁里放下把手时报的，不能等那把锁。默认什么都不做。
    fn retirable(&self, _session: SessionId) {}

    /// 照 `child` 造一个子会话：`session.created` 落了盘、会话表里有了它才交回编号。
    fn create(&self, child: Child) -> Pending<'_, Result<SessionId, String>>;

    /// 照 `child` 造一个 fork 子代理（施工 A-F 中，`agents.md`「fork 子代理」）：照父会话落了盘的日志，从派它的那次调用那一步
    /// 分叉，头几条落了盘、会话表里有了它才交回编号。默认造不了。
    fn fork(&self, _child: ForkChild) -> Pending<'_, Result<SessionId, String>> {
        Box::pin(async { Err("this core cannot fork a subagent".to_string()) })
    }

    /// 照 `advice` 问顾问（设计 `69-旗舰顾问.md` 第三节，施工 ADV-1）：旗舰池里没有可用模型的不造会话、不发请求，交回
    /// [`NotAdvised::NoModel`]；不然新开一个顾问会话（`continued` 的找父会话最近一次的那一个接着说），把问题作为父会话发来的
    /// 话送进去，等这一轮答完才交回回答。默认问不了。
    fn advise(&self, _advice: Advice) -> Pending<'_, Result<Advised, NotAdvised>> {
        Box::pin(async {
            Err(NotAdvised::Failed(
                "this core cannot ask an advisor".to_string(),
            ))
        })
    }

    /// 叫起会话 `session`（施工 7-6）：没在跑的照会话表的规矩载入，在跑的什么都不做。父会话载入以后叫起还没回报的子会话：
    /// 崩了的由它们自己补报、重启打断的接着干（`agents.md` 第八条）。
    fn open(&self, session: SessionId) -> Pending<'_, Result<(), String>>;

    /// 给会话 `session` 发一个命令，等回应：编号 `id`，谁发的 `by`。会话没在跑的，照会话表的规矩先载入。子会话向上回报也
    /// 经它交给父会话（施工 7-6，`crate::report`）。
    fn command(
        &self,
        session: SessionId,
        id: CommandId,
        by: By,
        command: Command,
    ) -> Pending<'_, Result<Outcome, String>>;

    /// 停下会话 `session`（施工 7-4，`agents.md` 第五条）：打断它在跑的一轮（排着的退回），再停掉它派出去、还没结束的，
    /// 连它们派的一起。打断记成 `by` 发的、编号 `id`。停好了才交回。会话没在跑的，照会话表的规矩先载入。
    fn stop(&self, session: SessionId, id: CommandId, by: By) -> Pending<'_, Result<(), String>>;

    /// 会话 `session` 这会儿的样子（施工 7-4）：照它的日志算，不载入它。
    fn peek(&self, session: SessionId) -> Pending<'_, Result<Peek, String>>;

    /// 本机的主会话（施工 C-3，`cross-session.md` 第一条第 2 款）：`session.created` 不带 `parent`、没删的，含调的这个
    /// 会话自己，不排先后。和协议的 `session.list` 同一个函数算：每个会话只读地读一遍日志，不载入它；读下一个之前看一眼
    /// `stop`，举起来了就不往下读，交回已经读到的。放会话的目录读不了、核心正在停：交回原因。
    fn sessions(&self, stop: Stop) -> Pending<'_, Result<Vec<MainSession>, String>>;

    /// 只读地开会话 `session` 的日志（施工 C-4，`cross-session.md` 第二条第 2 款）：不载入它，在跑的也读得到。核心正在停的
    /// 交回原因；放会话目录本身不必读了才知道读不读得到，日志坏了、读不了的要等交回的 [`Log`] 读的时候才知道。`history`
    /// 只在认出 `session` 参数写的是看得到的另一个会话（不是它自己）时才调它。
    fn read_log(&self, session: SessionId) -> Pending<'_, Result<Log, String>>;

    /// 会话 `session` 这时是不是没人看着的一次性会话（施工 C-5，`cross-session.md` 第三条第 4 款）：`send_message` 送到
    /// 以后照它说 `sent.txt` 还是 `held.txt`。调它之前这个会话已经经 [`SessionPort::command`] 送过一次，这时在会话表里
    /// 一定载入着；没在表里（会话表照它核对不出）的，当不是：读不出「没人看着」，照 `sent.txt` 说。
    fn held(&self, session: SessionId) -> Pending<'_, bool>;

    /// 会话 `watcher` 在等会话 `session` 空下来（施工 C-6，`cross-session.md` 第六条第 3 款）：交给 `session` 的 actor 记进
    /// 名单，不经内核、不进它的日志；它没载入的先载入。`watching` 是等的那一边这次订：记下它的那条工具结果的序号、从哪一刻
    /// 算起（起算时刻照系统时间，施工 FX-5：等的那一边的钟停在前头时交的是订的那一刻的系统时间，不是它账本里的）；通知的命令编号带着那个序号（施工 FX-3）：同一次订再交一遍，通知还是同一个编号，那边认得出是重的。交到了就回，
    /// 不等它空下来。
    ///
    /// # Errors
    ///
    /// 那个会话不在了（删了、找不到）：[`NotWatched::Gone`]，等的那一边记 `gone`。别的（它停了、核心正在停）：
    /// [`NotWatched::Failed`]，交回原因，等的那一边记一行运行日志。
    fn watch(
        &self,
        session: SessionId,
        watcher: SessionId,
        watching: PeerWatching,
    ) -> Pending<'_, Result<(), NotWatched>>;
}

/// 订「空了告诉我」没订上（施工 C-6）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotWatched {
    /// 那个会话不在了：删了、找不到。
    Gone,
    /// 别的原因：它停了、核心正在停。英文的一句，记进运行日志。
    Failed(String),
}

/// 端口交回的 future。
pub type Pending<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// 子会话是谁派的、第几层（`kernel/events-bodies.md`：`session.created` 的 `parent`、`depth`）。主会话没有。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lineage {
    /// 父会话。
    pub parent: SessionId,
    /// 第几层：父会话的加一，至少是 1。
    pub depth: u32,
    /// 父会话的默认工作区用的是哪个会话的（施工 5-14）：父会话自己 `session.created` 的 `workspace_from`，主会话没有。子会话照
    /// 它，没有的照父会话自己的。
    pub workspace_from: Option<SessionId>,
}

impl Lineage {
    /// 子会话的默认工作区用哪个会话的（施工 5-14）：父会话照别人的就照那个，不然是父会话自己。
    pub fn workspace_of(&self) -> SessionId {
        self.workspace_from
            .clone()
            .unwrap_or_else(|| self.parent.clone())
    }
}

/// 造一个子会话要的（`agents.md` 第一条第 1 条）：执行器照父会话这一刻的样子填好，会话表照它造。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    /// 父会话和第几层。
    pub lineage: Lineage,
    /// 造它的命令编号：`session.created` 的 `cause`，`by` 是父会话。
    pub command: CommandId,
    /// 人格：派的时候挑的（施工 P-2 补）；没挑的是无人格（施工 P-4 上）。
    pub persona: Option<String>,
    /// 场所：父会话的。
    pub venue: VenueId,
    /// 开始时的权限：父会话派它那一刻的，常用的那一级和只读开关都抄（只读开关以后跟着父会话变随 7-8）。
    pub permission: Permission,
    /// 有没有人能确认：父会话的。
    pub attended: bool,
    /// 工作目录：父会话这一轮的。
    pub cwd: String,
    /// 加进来的目录：父会话这一轮的。
    pub dirs: Vec<String>,
    /// 子会话用哪个模型（施工 8-8）：模型或 `@池`，记进它的 `session.created`。她写了池的是 `@<池>`（施工 8-8 补），没写的是
    /// 父会话这时生效的；都没有的是空的，子会话照它造出来那时的 `models.chat`。
    pub model: Option<String>,
    /// 子会话的预设（施工 P-2 上）：父会话的（C5 的默认）；父会话以前造的、没有预设的是空的。
    pub preset: Option<String>,
    /// 场所显示得了图片吗（施工 X-25）：父会话的。
    pub images: bool,
    /// 关起来的会话（施工 SU-4 中）：父会话的，场所会话派的子代理也关着。
    pub confined: bool,
    /// 关掉沙盒（施工 VL-4）：父会话派它那一刻的沙盒开关关着，记进子会话 `session.created` 的 `sandbox`，子会话一直照自己的级别跑，
    /// 父会话之后再换开关不追溯。本机派的是 `false`。
    pub unsandboxed: bool,
}

/// 造一个 fork 子代理要的（施工 A-F 中）：场所、权限、快照、模型、人格都照父会话落了盘的日志，只交这几样。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForkChild {
    /// 父会话和第几层。
    pub lineage: Lineage,
    /// 造它的命令编号：`session.created` 的 `cause`（`<父会话>/<编号>`），`by` 是父会话。
    pub command: CommandId,
    /// 派它的那次调用：分叉点是那一步的 `message.assistant`。
    pub call: CallId,
    /// 那一步每个调用的占位结果（`core/tool-results/forked.txt`）。
    pub placeholder: String,
    /// 只读（施工 SA-1）：子会话的只读开关打开。
    pub read_only: bool,
}

/// 问一次顾问要的（设计 69 第三节，施工 ADV-1）：执行器照父会话这一刻的样子填好，会话表照它找、造顾问会话。顾问会话没有工具、
/// 没有人格、钉旗舰池，`session.created` 的 `origin` 是 [`crate::ADVISOR_ORIGIN`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    /// 父会话和第几层。
    pub lineage: Lineage,
    /// 这次调用的命令编号（`<父会话>/advisor/<调用>`，`advice::command`）：新开的是 `session.created` 的 `cause`；问的那
    /// 一句另接 `/ask`。
    pub command: CommandId,
    /// 她的问题：原样作为父会话发来的话送进去，不加包装（设计 69 第一节第 4 条）。
    pub question: String,
    /// 接着这个会话最近一次的顾问会话说；没有的照新开。
    pub continued: bool,
    /// 场所：父会话的。
    pub venue: VenueId,
    /// 开始时的权限：父会话这一刻的，只读开关打开（顾问没有工具，只读是兜底）。
    pub permission: Permission,
    /// 工作目录、加进来的目录：父会话这一轮的。
    pub cwd: String,
    /// 加进来的目录。
    pub dirs: Vec<String>,
    /// 场所显示得了图片吗：父会话的。
    pub images: bool,
    /// 关起来的会话：父会话的。
    pub confined: bool,
}
