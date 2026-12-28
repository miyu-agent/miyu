//! 这个 crate 的集成测试并成一个程序（施工 0-3 三补，`internal/construction/0-3-三平台CI（三补）.md`）：一个文件一个模块，
//! `support` 只编一次，只链接一次。自己装日志订阅者的几个照旧各是各的程序（调用点记下谁在听是全进程的，同一个进程里
//! 别的测试同时碰到会漏听；全局的一个进程只能装一次），
//! 在 `Cargo.toml` 里另列。新加的测试文件在下面添一行。

mod support;

mod advisor;
mod ask_user;
mod audit_data_root;
mod background;
mod budget;
mod checked;
mod edit;
mod edit_shapes;
mod glob;
mod grep;
mod grep_bounds;
mod human;
mod human_history;
mod jobs;
mod jobs_binary;
mod package;
mod packages;
mod person;
mod read;
mod read_image;
mod sandbox_thread;
mod script;
mod script_settings;
mod script_state;
mod script_uncached;
mod send_message;
mod session_usage;
mod sessions;
mod shell;
mod shell_binary;
mod shell_held;
mod shell_sandbox;
mod shell_saved;
mod shell_seen;
mod show;
mod stop;
mod subagent;
mod trash;
mod walk_home;
mod watch;
mod write;
