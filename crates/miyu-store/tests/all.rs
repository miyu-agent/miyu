//! 这个 crate 的集成测试并成一个程序（施工 0-3 三补，`internal/construction/0-3-三平台CI（三补）.md`）：一个文件一个模块，
//! `support` 只编一次，只链接一次。自己装日志订阅者的几个照旧各是各的程序（调用点记下谁在听是全进程的，同一个进程里
//! 别的测试同时碰到会漏听；全局的一个进程只能装一次），
//! 在 `Cargo.toml` 里另列。新加的测试文件在下面添一行。

mod support;

mod human;
mod human_languages;
mod human_package;
mod knowledge;
mod knowledge_documents;
mod knowledge_floor;
mod knowledge_formats;
mod knowledge_manage;
mod knowledge_mount;
mod knowledge_package;
mod knowledge_pending;
mod knowledge_progress;
mod knowledge_queue;
mod knowledge_search_pending;
mod knowledge_write;
mod memory;
mod memory_extracted;
mod memory_follow;
mod memory_imported;
mod memory_keywords;
mod memory_lazy;
mod memory_personas;
mod recall;
mod recall_marks;
mod recall_places;
mod recall_stamps;
mod recall_turns_eval;
mod recall_uses;
mod recall_vectors;
mod removed_life;
mod snapshot;
mod usage;
mod usage_convert;
mod usage_purged;
