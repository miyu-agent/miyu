//! Miyu 的存储执行器（`internal/designs/07-存储.md`）：第 3 层，做真的 I/O。
//!
//! 内核只把要追加的事件、要存的内容写成动作交出来（`02-内核.md` 第四节「执行器怎么回动作」），
//! 这里把它们真的写到磁盘上。现在有的：
//!
//! - [`mod@env`]：找数据根要看的几样，从进程里读一次；系统的语言（施工 8-1）；
//! - [`root`]：数据根和缓存目录在哪，第一次用时建好骨架；
//! - [`log`]：会话日志，按段存成 JSONL，一批一次写入、一次同步，打开时自检；
//! - [`sweep`]：读一遍会话日志、边读边过有效历史，前面谁都撤不到的那一截交给调的一方收下就放掉（施工 V-43 从端点挪来，V-45 `history` 也用）；
//! - [`blob`]：大内容按内容哈希存，先写临时文件、同步、再改名，读的时候核对哈希；
//! - [`generated`]：核心生成的派生文件，一样的不写，不一样的先写临时文件再替换（施工 8-1）；
//! - [`config_file`]：读、写配置文件，写的时候顺着链接、先写临时文件再替换、替换前再读一次（施工 8-2、8-3）；
//! - [`journal`]：日志 `journal.jsonl`，配置的改动、项目配置的信任一行一条（施工 8-3）；
//! - [`secrets`]：密钥文件，照配置文件的规矩读写，Unix 上 0600，别人读得到的说出来（施工 8-5）；
//! - [`resources`]：资源目录在哪，读出一个人格要用的原文，交给 `miyu-policy` 拼快照；
//! - [`outputs`]：工具交回的字太长时完整的那一份，在 `var/tmp/` 下，有上限、照时限清（施工 SO-1）；
//! - [`releases`]：安装脚本装在家目录的版本目录，程序在哪一版里、稳定的入口（施工 UP-8）；
//! - [`human`]：资源目录里给人看的字，照说法换成一句话（施工 4-5 上）；
//! - [`jobs`]：会话目录下后台命令的输出（施工 7-3）；
//! - [`trash`]：回收处，删掉的会话挪进来、满了时限再真删（施工 3-8 三补）；
//! - [`index`]：会话列表的索引，SQLite，派生的，随时可以删掉照日志重建（施工 3-8 七补）；
//! - [`usage`]：用量汇总，SQLite，派生的：会话日志里的请求、`journal.jsonl` 里删掉的会话和一次性调用（施工 8-15）；两份库怎么开、
//!   坏了怎么删掉重建在 [`mod@sqlite`]；
//! - [`recall`]：检索库，SQLite 的 FTS5，照关键词找，派生的；切词在 `miyu-recall`（施工 R-1）；
//! - [`watch`]：监视配置文件所在的目录，按文件名认，合并连着来的变动（施工 8-4）。

pub mod access;
pub mod attachments;
pub mod blob;
pub mod bundle;
pub mod cache;
pub mod config_file;
mod durable;
pub mod env;
pub mod extensions;
pub mod generated;
pub mod human;
pub mod index;
pub mod jobs;
pub mod journal;
pub mod knowledge;
pub mod layers;
mod links;
pub mod log;
pub mod logins;
pub mod memory;
pub mod outputs;
pub mod overrides;
pub mod packages;
pub mod personas;
pub mod prefs;
pub mod presets;
mod private_json;
pub mod program;
pub mod projects;
pub mod recall;
pub mod releases;
pub mod resources;
pub mod root;
pub mod schedules;
pub mod scripts;
pub mod secrets;
pub mod shell;
pub mod skills;
pub mod slash;
pub mod sqlite;
pub mod sweep;
pub mod terminal;
pub mod trash;
pub mod usage;
pub mod watch;

#[cfg(test)]
mod test_support;
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;
