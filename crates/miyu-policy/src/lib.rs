//! 策略快照（`internal/designs/03-事件模型.md` E5，施工 3-6 上）：一个会话发请求要用的全部字和几样开关，
//! 按内容哈希存档，任何时候回放都能逐字节重现当时的请求。
//!
//! 第 2 层，纯逻辑。读文件是执行器的事（`miyu-store` 的资源目录），这里收读好的原文 [`Sources`]：
//!
//! - [`compose()`]：拼成 [`Snapshot`]，system 照 `internal/designs/26-提示词.md` 第四节拼；
//!   [`Snapshot::with_tools`] 带上工具面（施工 4-1），[`ToolEntry::offer`] 照会话开局时的配置填一个参数能选的几个（施工
//!   8-8 补）；
//! - [`Snapshot::to_bytes`]、[`Snapshot::hash`]、[`Snapshot::from_bytes`]：规范的字节、内容哈希、读回来；
//! - [`Snapshot::policy`]、[`Snapshot::driver_texts`]：照快照造出内核的策略、驱动的占位。

mod appended;
mod attached_path;
mod bare;
mod blob_missing;
mod compose;
mod drivers;
mod facts;
pub mod features;
mod forward;
mod group;
mod guard;
mod harness;
mod hosted_tool;
mod image_name;
mod jobs;
pub mod memory;
mod open_path;
mod outline;
pub mod overrides;
mod path_only;
mod pause;
mod peers;
pub mod persona;
pub mod preset;
mod private_media;
mod profile;
mod project;
pub mod provider_search;
mod rebuild;
mod recap;
mod schedule;
pub mod script;
mod shorten;
pub mod shown;
pub mod skill;
pub mod slash;
mod snapshot;
mod statics;
pub mod steps;
mod text_file;
mod title;
mod tools;
mod vision;

#[cfg(test)]
mod test_support;

pub use appended::{APPEND_MAX, MCP_KEY, is_mcp};
pub use attached_path::AttachedPathTexts;
pub use blob_missing::BlobMissingTexts;
pub use compose::{CoreLines, LAYOUT, PersonaTexts, Sources, Wrap, compose};
pub use drivers::DriverPlaceholders;
pub use facts::{ChannelTexts, FactTexts};
pub use forward::ForwardTexts;
pub use group::{GroupChat, GroupRecent, RECENT_BUDGET};
pub use guard::GuardTexts;
pub use harness::HarnessTexts;
pub use hosted_tool::HostedToolTexts;
pub use image_name::ImageNameTexts;
pub use jobs::{DEPTH as JOB_DEPTH, JobNumbers, JobTexts, REPORT_CHARS};
pub use open_path::OpenPathTexts;
pub use outline::{OUTLINE, OutlineNumbers, OutlineTexts};
pub use path_only::PathOnlyTexts;
pub use pause::{PAUSE, PauseNumbers};
pub use peers::{PEERS, PeerIdleTexts, PeerNumbers, PeerTexts};
pub use preset::PresetPin;
pub use private_media::PrivateMediaTexts;
pub use profile::{ABOUT_MAX, NAME_MAX, Profile};
pub use project::block as project_block;
pub use provider_search::{SearchOffer, SearchPin};
pub use rebuild::{REBUILD, RebuildNumbers, RebuildTexts, SkillNumbers};
pub use recap::{RECAP, RecapNumbers, RecapTexts};
pub use schedule::ScheduleTexts;
pub use shorten::{SHORTEN, ShortenNumbers, ShortenTexts};
pub use snapshot::{
    BuildError, CompactionNumbers, CompactionTexts, CoreTexts, LINE_PERCENT, PermissionTexts,
    Snapshot, SnapshotError, ToolResultTexts, TurnEndedTexts,
};
pub use statics::OffTexts;
pub use text_file::TextFileTexts;
pub use title::{TITLE, TitleNumbers, TitleTexts};
pub use tools::lazy::Directory as ToolDirectory;
pub use tools::{Choice, LazyGroup, RunTexts, ToolEntry, sent_names};
pub use vision::{ImageDescriptionTexts, VisionTexts};
