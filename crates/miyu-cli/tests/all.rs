//! 这个 crate 的集成测试并成一个程序（施工 0-3 三补，`internal/construction/0-3-三平台CI（三补）.md`）：一个文件一个模块，
//! `support` 只编一次，只链接一次。自己装日志订阅者的几个照旧各是各的程序（调用点记下谁在听是全进程的，同一个进程里
//! 别的测试同时碰到会漏听；全局的一个进程只能装一次），
//! 在 `Cargo.toml` 里另列。新加的测试文件在下面添一行。

mod support;

mod acp;
mod agents;
mod ask;
mod attach;
mod commands;
mod compact;
mod config;
mod from;
mod jsonl;
mod kb;
mod login;
mod memory;
mod opening;
mod pkg_approve;
mod pkg_info_path;
mod pkg_installed;
mod pkg_page;
mod pkg_source;
mod pkg_stages;
mod pkg_switch;
mod recap;
mod redo;
mod rename;
mod resync;
mod schedule;
mod session;
mod setup;
mod setup_custom;
mod setup_skip;
mod steps;
mod undo;
