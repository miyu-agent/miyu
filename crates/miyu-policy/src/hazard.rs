//! 毁灭性的命令（施工 5-17，`internal/designs/11-权限与沙盒.md` 第四节「高危命令照规则拦」、A19）：照一条命令的字面认出最直接的
//! 几种，防的是她一时糊涂，不是刻意绕的人。认出来的说哪一种（[`Kind`]），一律直接拒（施工 SEC-8，2026-12-01 项目主人定：不再
//! 有问人的那几种，确认打断整个工作流；原来问人的里面 git 的五种、删数据根改成拒，别的不再拦；施工 HZ-2，2026-12-07 项目主人定只留五种：删根、删家目录、删系统目录、删数据根、删远端仓库）。
//!
//! 照 Codex、Claude Code、opencode、dsh、Gemini CLI 的现成做法（调研 2026-10-20）：先拆成一个个简单命令（`lex.rs`），看穿
//! `sudo`、`env`、`sh -c` 这类外壳；删什么照解析出的目标判（家目录、根目录、系统目录表里的那几个、数据根），不照有没有 `-f`；
//! 删的目标说不清（变量、命令替换）的不报。纯逻辑：路径只照字面换（`~`、`$HOME`、
//! 相对的接工作目录、`..`），不碰磁盘。

mod fed;
mod fresh;
mod lex;
mod moves;
mod paths;
mod remote;
mod rules;
mod vars;
mod windows;

pub use rules::assess;
pub use windows::assess_powershell;

/// 认出来的是哪一种。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 删根目录。
    DeleteRoot,
    /// 删家目录（或者它上面的）。
    DeleteHome,
    /// 删系统目录表（`paths.rs` 的 `SYSTEM_DIRS`）里的目录：`/usr`、`/etc`、`/home` 这一层，Windows 的 `C:\Windows` 这一层。
    DeleteSystem,
    /// 删掉、挪走、扔进回收站 Miyu 的数据根，或者装着它的目录。
    DeleteDataRoot,
    /// 删远端的仓库（施工 SEC-11）：`gh repo delete` 这类，用 DELETE 调删仓库的接口（`remote.rs`）。
    RemoteRepoDelete,
}

impl Kind {
    /// 每一种：各有一句说它做了什么，基础系统照这张表读。
    pub const ALL: [Kind; 5] = [
        Kind::DeleteRoot,
        Kind::DeleteHome,
        Kind::DeleteSystem,
        Kind::DeleteDataRoot,
        Kind::RemoteRepoDelete,
    ];

    /// 写法：拒的那一句照它找（`shell/hazard/<写法>.txt`，`_` 换成 `-`），给人看的说法照它接（`shell/hazard-<写法>`）。
    pub const fn code(self) -> &'static str {
        match self {
            Kind::DeleteRoot => "delete_root",
            Kind::DeleteHome => "delete_home",
            Kind::DeleteSystem => "delete_system",
            Kind::DeleteDataRoot => "delete_data_root",
            Kind::RemoteRepoDelete => "remote_repo_delete",
        }
    }
}

/// 判的时候要的，都是绝对路径的写法（真实的位置更好，照字面比）。
#[derive(Debug, Clone, Copy)]
pub struct Places<'a> {
    /// 这一轮的工作目录：相对的照它接。
    pub cwd: &'a str,
    /// 系统的家目录：`~`、`$HOME` 照它接。
    pub home: Option<&'a str>,
    /// 这台机器上的用户和他们的家目录（施工 SEC-8）：`~名字` 照它接，当前用户的照 [`Places::home`]。没有的名字 shell 不展开，
    /// 照字面是当前目录下一个叫 `~名字` 的文件。照 `/etc/passwd` 读（基础系统读好交来，这一层不碰磁盘）；Windows 上没有
    /// `~名字` 这种写法，空的。
    pub users: &'a [(&'a str, &'a str)],
    /// Miyu 的数据根：删它自己、装着它的拒；里面的同别处（施工 RO-4：原来另交放默认工作区的目录，那里面的不算，随里面的都
    /// 不算拿掉了）。
    pub data_root: &'a str,
}

#[cfg(test)]
mod tests;
