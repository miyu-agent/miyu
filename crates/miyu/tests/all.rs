//! 这个 crate 的集成测试并成一个程序（施工 0-3 三补，`internal/construction/0-3-三平台CI（三补）.md`）：一个文件一个模块，
//! `support` 只编一次，只链接一次。自己装日志订阅者的几个照旧各是各的程序（调用点记下谁在听是全进程的，同一个进程里
//! 别的测试同时碰到会漏听；全局的一个进程只能装一次），
//! 在 `Cargo.toml` 里另列。新加的测试文件在下面添一行。

mod support;

mod ask;
mod ask_stdin;
mod call;
mod client_wait;
mod commands;
mod compact;
mod config;
mod config_keys;
mod core;
mod core_start;
mod core_stopped;
mod crash;
mod crash_kept;
mod dev_home;
mod early_words;
mod heads;
mod kb;
mod leftovers;
mod link_preview;
mod login;
mod login_ticket;
mod login_tty;
mod memory;
mod memory_account;
mod mermaid_fonts;
mod no_proxy;
#[cfg(unix)]
mod open_files;
mod package_off;
mod packages;
mod packages_live;
mod pkg;
mod pkg_group;
mod pkg_pack;
mod pkg_progress;
mod pkg_session;
mod recap;
mod redo;
mod rename;
mod rescue;
mod settings;
mod setup;
#[cfg(unix)]
mod stop_kept;
#[cfg(unix)]
mod stopping;
#[cfg(unix)]
mod stopping_create;
#[cfg(unix)]
mod stopping_early;
mod system_roots;
mod takeover;
#[cfg(unix)]
mod terminal;
#[cfg(unix)]
mod terminal_front;
#[cfg(unix)]
mod thrifty;
mod tuned;
mod undo;
#[cfg(unix)]
mod waiting;
mod wal;
