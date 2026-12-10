//! 会话 actor（`internal/designs/02-内核.md` 第七节「会话 actor 怎么跑」，施工 3-7 中）：把内核的会话
//! 状态机接上磁盘。
//!
//! 一个会话一个异步任务。人的命令、执行器的回报都进它的收件箱，一条一条送进内核；内核交出的动作
//! 照 02 第四节「执行器怎么回动作」的表回。追加的事件写进会话日志、同步到磁盘了，才回应命令、
//! 才推给订阅的头（`07-存储.md` S4）。
//!
//! - [`create()`]：造一个会话，照人格存下策略快照（核心要停时不造的是 [`create_until`]，施工 CS-9）；
//! - [`load()`]：从磁盘载入一个会话，照快照重建策略；
//! - [`Handle`]：发命令、订阅、有计划地停下；[`Backlog`]：订阅时要补发的那一截（施工 3-8 六补）；[`Shown`]：给头看的限额和
//!   会话接下来请求的模型（[`Next`]，施工 8-10）；
//! - [`Models`]、[`ModelPort`]：给会话造请求模型的端口，和端口本身。[`Routes`] 照配置挑供应商、钉 key，经驱动和
//!   HTTP 执行器请求（施工 3-7 下、8-6），测试里照剧本回；[`ModelData`]：核心一份的模型资料，[`refresh_list`]：拉供应商的
//!   模型列表（施工 8-7）；[`OneShot`]：模型调用口的一次性入口，和会话的路由共用一份底子，发一次、拿整段回答（[`Ask`]、
//!   [`Answer`]、[`Unanswered`]，施工 8-20）；
//! - [`new_id`]：新的会话编号；
//! - [`SessionPort`]：造子会话、给别的会话发命令的端口（施工 7-5），会话表实现、造会话和载入时交进来。
//! - [`Jobs`]：执行器的任务表，核心里一张：后台命令活过起它的那次调用（施工 7-3）；
//! - [`Configs`]、[`ConfigSource`]：会话从哪取配置，回合开始时冻结一份（[`TurnConfig`]），这一轮的请求都照它（施工 8-4），
//!   连同取 key 的办法（[`Turn`]，施工 8-6）；取之前照端点交的 [`ConfigReread`] 先对一次盘（施工 CR-1）。
//! - 用量（施工 8-15）：日志每落一批顺手写进用量汇总（`store.rs`），`session_usage` 的端口在 `usage.rs`；金额在路由备好
//!   这一次时照价格算（[`Reports::billed`]）。

mod actor;
mod advice;
mod agents;
mod appended;
mod attached;
mod backlog;
mod blocking;
mod clock;
mod config;
mod current;
mod default_workspace;
mod driver_ask;
mod effects;
mod embed;
mod guard;
mod handle;
mod heap;
mod job_ids;
mod jobs;
mod kinds;
mod knowledge;
mod lettering;
mod lines;
pub mod loading;
mod memory;
mod messages;
mod onlooker;
mod open;
mod path_text;
mod peers;
mod pictures;
mod plugins;
mod port;
pub mod prefix;
mod project_docs;
pub mod rates;
mod report;
mod reread;
mod route;
mod sandbox;
mod sessions;
pub mod settings;
mod shown;
mod skills;
mod snapshot;
mod spawn;
mod store;
pub mod switches;
#[cfg(feature = "testkit")]
pub mod testkit;
mod timing;
mod tools;
mod usage;

pub use advice::{ADVISOR_ORIGIN, advising};
pub use agents::job_in;
pub use appended::mcp_key;
pub use backlog::Backlog;
pub use clock::new_id;
pub use config::{ConfigReread, ConfigSource, Configs, Turn, TurnConfig, fixed, fixed_with};
pub use current::{Current, Tally};
pub use embed::{
    EmbedSetup, Embedder, IDLE as EMBED_IDLE, MAX_TEXT as MAX_EMBED_TEXT, Unavailable,
};
pub use handle::context::{Charged, Context, Spent, SystemPart};
pub use handle::{Ended, Handle, Hold, Pushed, Retire, Retiring, Stopped, Subscription};
pub use heap::trim_soon;
pub use jobs::{Jobs, Peek, Unreadable, peek};
pub use memory::{
    CardRefused, DreamBatch, DreamFeed, DreamResult, DreamRoom, DreamSessions, DreamSpec, Dreamed,
    Dreaming, EMBED_LOCAL, ExtractTexts, Extraction, Filter, Following, Imported, Keeper, Listener,
    Memory, MergeTexts, NotDreamed, Query, RecallTexts, Stamp, SummaryTexts, TagTexts, Using,
    Vectors,
};
pub use onlooker::Onlooker;
pub use open::{
    Create, CreateError, Fork, ForkError, ForkedBase, GroupSettings, Installed, Load, LoadError,
    OfferedFeatures, Placed, PresetPlaces, SwitchedOff, ToolOverrides, Within, Workplace, create,
    create_until, fork, fork_handing, load, load_placed, preview, preview_context, preview_parts,
};
pub use path_text::path_text;
pub use plugins::VenuePlugins;
pub use port::{ASIDE_LIMIT, Cancel, ForSession, ModelPort, Models, Reports, Sight};
pub use route::{
    Answer, Ask, Broken, CatalogReader, CatalogWant, CatalogWanted, Declared, DriverAsk,
    DriverPending, DriverPort, FIRST_CATALOG_WAIT, Holding, IDLE, LISTING_CAP, LISTING_FILE,
    LOCAL_WAIT, Listed, Missing, ModelData, ModelDirs, NotYet, Observed, OneShot, Probe, Probed,
    QUOTA_REUSE, RECALL_CAP, RECALL_FILE, REFETCH, Retirement, Routes, Running, STALE, Stage,
    Unanswered, Watched, driver_check, find_local, probe, quota, read_observed, refresh_list,
};
pub use shown::{Next, Shown};
pub use spawn::{Advice, Child, ForkChild, Lineage, NotWatched, Pending, SessionPort};

/// 运行日志的来源：`session`（`28-运行日志.md` 第二节）。
const TARGET: &str = "miyu::session";
