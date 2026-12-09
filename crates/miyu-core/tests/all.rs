//! 这个 crate 的集成测试并成一个程序（施工 0-3 三补，`internal/construction/0-3-三平台CI（三补）.md`）：一个文件一个模块，
//! `support` 只编一次，只链接一次。自己装日志订阅者的几个照旧各是各的程序（调用点记下谁在听是全进程的，同一个进程里
//! 别的测试同时碰到会漏听；全局的一个进程只能装一次）；量整个进程的内存的也是（`memlog.rs`：别的测试并着跑也在分配，
//! 量到的涨幅不全是它自己的），在 `Cargo.toml` 里另列。新加的测试文件在下面添一行。

mod support;

mod catalog;
mod catalog_compact;
mod catalog_measure;
mod catalog_recall;
mod catalog_wanted;
mod closing;
mod config_words;
mod embed_package;
mod embedding_names;
mod handover;
mod human_wording;
mod logos;
mod packages;
mod packaging;
mod search_source;
mod serve;
mod settings;
mod settings_names;
mod settings_removed;
mod tools;
mod workers;
