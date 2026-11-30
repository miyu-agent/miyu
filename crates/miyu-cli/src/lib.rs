//! 命令行的头（`internal/designs/22-命令行.md`，施工 3-9 下）：`miyu ask`，最薄的头，也是协议的参考实现；`miyu undo`（`miyu rewind`）、
//! `miyu restore`（施工 4-7 下，改名施工 4-7 补）。
//!
//! - [`Ask`]：`miyu ask` 的参数；[`ask()`]：跑一次，交回退出码；
//! - [`Undo`]：`miyu undo`、`miyu restore` 的参数；[`undo()`]：撤一次（恢复一次），交回退出码；[`undo_on`]：在连上了的
//!   连接上撤一次，测试照它在进程里走一遍；
//! - [`talk`]：在一条连上了的连接上把一句话说完：握手、找会话、订阅、发、跟着那一轮边收边打。测试照它在
//!   进程里走一遍；
//! - [`Redo`]：`miyu redo` 的参数；[`redo()`]：重做一次，交回退出码；[`redo_on`]：在连上了的连接上重做一次，测试照它在
//!   进程里走一遍（施工 4-7 再补）；
//! - [`Compact`]：`miyu compact` 的参数；[`compact()`]：压一次，交回退出码；[`compact_on`]：在连上了的连接上压一次，
//!   测试照它在进程里走一遍（施工 6-8）；
//! - [`Mcp`]：`miyu mcp` 的参数；[`mcp()`]：登录要浏览器授权的网址 MCP 服务，交回退出码（施工 X-42 上）。
//! - [`Recap`]：`miyu recap` 的参数；[`recap()`]：要一句回顾，印出来，交回退出码；[`recap_on`]：在连上了的连接上要一次，
//!   测试照它在进程里走一遍（施工 3-8 四补）；
//! - [`Rename`]：`miyu rename` 的参数；[`rename()`]：给会话起名，交回退出码；[`rename_on`]：在连上了的连接上起一次名，
//!   测试照它在进程里走一遍（施工 3-8 五补）；
//! - [`Session`]：`miyu session export`、`import` 的参数；[`session()`]：导出、导入会话的原始包，交回退出码；[`session_on`]：在连上了的连接上办一次，测试照它在进程里走一遍（施工 SE-1 中上）；
//! - [`Service`]：`miyu service enable`、`disable`、`status` 的参数；[`service()`]：替本人装、卸、看开机或登录就起核心的服务，交回退出码（施工 Z-1 下）
//! - [`Upgrade`]：`miyu upgrade` 的参数；[`upgrade()`]：升级 Miyu 本身，或者说该用哪个包管理器，交回退出码（施工 RL-4）；
//! - [`Rescue`]：`miyu rescue` 的参数；[`rescue()`]：不经过核心，照 Miyu 的对话模型拉起 `litemiyu --rescue`，交回它的退出码（施工 RC-1）；
//! - [`Config`]：`miyu config` 的参数；[`config()`]：看配置一次，交回退出码；[`config_on`]：在连上了的连接上办一次，
//!   测试照它在进程里走一遍（施工 8-2）；
//! - [`Provider`]（子命令 [`Login`]、[`ProviderList`]、[`Logout`]）：`miyu provider login`、`list`、`logout` 的参数；[`login()`]：存、列、删一次 key，交回退出码；[`login_on`]：
//!   在连上了的连接上办一次，测试照它在进程里走一遍（施工 8-5）；
//! - [`Setup`]：`miyu setup` 的参数；[`setup()`]：第一次接入模型，交回退出码；[`setup_on`]：在连上了的连接上走一遍；
//!   [`model_ready_on`]：`miyu ask` 说话之前看有没有模型、没有就先走一遍（施工 8-11）；
//! - [`Acp`]：`miyu acp` 的参数；[`acp()`]：当编辑器的 ACP agent，交回退出码；[`acp_on`]：在连上了的连接上对着一对读写跑，
//!   测试照它在进程里当编辑器（施工 ACP-6）；[`AcpReconnect`]：核心断了以后怎么再连上，测试给自己的（施工 ACP-9）；
//! - [`language`]：给人看的话跟着界面语言。

mod acp;
mod ask;
mod bus;
mod call;
mod compact;
mod config;
mod core_start;
mod core_status;
mod core_stop;
mod dev;
mod diagnostic;
pub mod head;
pub mod help;
mod kb;
pub mod language;
mod link;
mod login;
mod mcp;
mod memory;
mod misuse;
pub mod packages;
mod pkg;
mod recap;
mod redo;
mod rename;
mod rescue;
mod rpc;
mod schedule;
mod service;
mod session;
mod setup;
mod shown;
mod startup;
mod takeover;
#[cfg(test)]
mod text_rules;
mod undo;
mod upgrade;

pub use acp::{Acp, Linked as AcpLinked, Reconnect as AcpReconnect, acp, serve as acp_on};
pub use ask::{
    Ask, Format, Opening, Output, Permission, PersonaChoice, Plan, Screen, Target, ask, exit, talk,
};
pub use bus::{Bus, BusCommand, bus, bus_on};
pub use call::call;
pub use compact::{Compact, CompactPlan, compact, compact_on};
pub use config::{
    Check, Config, ConfigCommand, ConfigPlan, Console, Terminal, check, config, config_on,
};
pub use core_start::{core_start, core_start_on};
pub use core_status::{NOT_RUNNING, core_status, core_status_on};
pub use core_stop::{core_stop, core_stop_on};
pub use dev::{Dev, DevCommand, dev, dev_on};
pub use kb::{Kb, KbCommand, KbPlan, kb, kb_on};
pub use login::{
    KeyArgs, KeyCommand, Login, LoginPlan, Logout, Provider, ProviderCommand, ProviderList, login,
    login_on,
};
pub use mcp::{Mcp, McpCommand, mcp};
pub use memory::{Clear as MemoryClear, Memory, MemoryCommand, MemoryPlan, memory, memory_on};
pub use misuse::{misuse, misuse_offering};
pub use pkg::{Pkg, PkgCommand, PkgPlan, pkg, pkg_on};
pub use recap::{Recap, RecapPlan, recap, recap_on};
pub use redo::{Redo, RedoPlan, redo, redo_on};
pub use rename::{Rename, RenamePlan, rename, rename_on};
pub use rescue::{Rescue, rescue};
pub use schedule::{
    Add as ScheduleAdd, Schedule, ScheduleCommand, SchedulePlan, interval, moment, schedule,
    schedule_on,
};
pub use service::{Service, ServiceAction, service};
pub use session::{Session, SessionCommand, session, session_on};
pub use setup::{HeadEnv, Setup, SetupPlan, model_ready_on, setup, setup_on};
pub use undo::{Direction, Undo, UndoPlan, undo, undo_on};
pub use upgrade::{Upgrade, upgrade};
