//! `miyu upgrade`（施工 RL-4，设计 `12-进程形态与分发.md` 第五节 R10、`59-发版.md` 第三节第 2 条、第四节）：升级 Miyu 本身，
//! 或者告诉人该用哪个包管理器。
//!
//! - [`Upgrade`]：参数；[`upgrade()`]：跑一次，交回退出码；
//! - 只算不做的在 `plan.rs`（版本、挑发布）、`marker.rs`（安装标记），订阅里的标签在 `feed.rs`，找要升到的发布在 `found.rs`，
//!   怎么走在 `flow.rs`，下载在 `net.rs`（测试换替身），换文件在 `swap.rs`；发行版里的系统包在 `system.rs`、只看不升在 `check.rs`、
//!   托盘发起的装完重开托盘在 `reopen.rs`（施工 UP-6）。
//!
//! 输出是给人看的：跟界面语言，成了印在标准输出上，没成印在标准错误上。不连核心，数据根一个字节都不碰。

mod check;
mod desktop;
mod feed;
mod flow;
mod found;
mod marker;
mod net;
mod plan;
mod releases;
mod reopen;
mod script;
mod swap;
mod system;
#[cfg(test)]
mod tests;

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;

use crate::Format;
use crate::ask::exit;
use crate::language::{self, Language};

pub(crate) use check::Checked;
pub(crate) use found::download_page;
pub(crate) use marker::Channel;
pub(crate) use net::NetError;
pub(crate) use plan::Version;

/// `miyu upgrade` 的参数。给人看的说明在帮助页里（[`crate::help`]）。
#[derive(Debug, Clone, Args)]
pub struct Upgrade {
    /// 预发布也算（演练用）。长选项写完整的词，同 GitHub、`gh` 的 prerelease（主人 11-05 定，原来叫 `pre`，不留别名）。
    #[arg(long)]
    pub prerelease: bool,
    /// 不问，直接升。
    #[arg(long)]
    pub yes: bool,
    /// 只看不升（施工 UP-6）：有没有新版、谁装的、能不能自己升、要敲哪条命令。
    #[arg(long)]
    pub check: bool,
    /// `--check` 的输出：给人看的字，或者一行 JSON（托盘照它办）。
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub format: Format,
    /// 安装脚本装的：`current` 指回上一版（施工 UP-8）。
    #[arg(long, conflicts_with = "check")]
    pub rollback: bool,
    /// 托盘发起的（施工 UP-6、托盘 AP-26）：托盘先退出，装完（升成了、没成都算）重新打开它。帮助页不写。
    #[arg(long, hide = true)]
    pub reopen: bool,
}

/// 问「升不升」的回答。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    /// 升。
    Yes,
    /// 不升。
    No,
    /// 没得答：标准输入关着。
    Closed,
}

/// 走到哪一步了。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    /// 在下载这个压缩包。
    Downloading(String),
    /// 在解开、查新版。
    Checking,
    /// 在换。
    Replacing,
    /// 在交给包管理器装（施工 UP-6）。
    Installing,
}

/// 走完了要说的那一句。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// 包管理器装的：谁装的、说用哪条命令。
    PackageManager(Channel, &'static str),
    /// 没有标记（手工解开的压缩包）：只说去哪下。
    Unmarked(String),
    /// 标记文件读不了、写得不对：在哪、为什么。
    BadMarker(PathBuf, String),
    /// 这一版没编进发版公钥：不自己升级。
    NoKeys,
    /// 这种系统不在发的四种里：带发行页（施工 WN-1：提示去那里拿源码）。
    UnknownSystem(String),
    /// 没拿到。
    Net(NetError),
    /// 发行版列表的地址回的不是 Atom 订阅（空的、网页、不是 UTF-8 的，施工 UP-4）：那个地址。
    BadFeed(String),
    /// 一个能用的发布都没有。
    NoRelease,
    /// 还没有正式版，列表里有预发布（不带 `--prerelease` 时，施工 RL-4补2）。
    OnlyPre,
    /// 已经是最新的：现在这一版。
    UpToDate(String),
    /// 问了，答不升。
    Cancelled,
    /// 要问，没得答。
    Unconfirmed,
    /// 发布里少了这个文件（或者清单里没有它那一行）。
    MissingAsset(String),
    /// 签名验不过：原话。
    BadSignature(String),
    /// 校验和清单写得不对：原话。
    BadSums(String),
    /// 下载的压缩包和清单的哈希对不上：哪一个。
    HashMismatch(String),
    /// 新版里少了这几样。
    BadPackage(Vec<String>),
    /// 新版的 `miyu --version` 报的不对。
    WrongVersion {
        /// 该报的。
        expected: String,
        /// 报的。
        said: String,
    },
    /// 装的目录没有写权限：不提权。
    NotWritable(PathBuf),
    /// 没成：哪一步，系统的原话。
    Failed(String, String),
    /// 只看不升（`--check`，施工 UP-6）。
    Checked(Checked),
    /// 系统包：名单里一个都没装（标记写着系统包，包管理器却查不到）。
    NoPackages,
    /// 系统包：没有 `pkexec`、又不是 root，不自己 `sudo`：整条命令（下载的包留着）。
    NeedsRoot(String),
    /// 系统包：认证框里取消了（`pkexec` 退出码 126）。
    AuthCancelled,
    /// 系统包：没授权或者认证出错（`pkexec` 退出码 127）。
    AuthFailed,
    /// 新的 MSI 交给 Windows 安装程序了（施工 UP-7）：要装的版本。`miyu upgrade` 马上退出，安装程序停掉旧的、装好以后打开托盘。
    MsiStarted(String),
    /// 桌面版的 `.app` 换好了（施工 UP-7）：从哪一版到哪一版，换的是哪一个。
    AppReplaced {
        /// 原来的版本。
        from: String,
        /// 新的版本。
        to: String,
        /// 换掉的 `.app`。
        app: PathBuf,
    },
    /// 系统包装好了：从哪一版到哪一版，装了哪几个包。
    Installed {
        /// 原来的版本。
        from: String,
        /// 新的版本。
        to: String,
        /// 一起装的包。
        packages: Vec<String>,
    },
    /// 升好了：从哪一版到哪一版；删不掉、留着的旧版目录。
    Upgraded {
        /// 原来的版本。
        from: String,
        /// 新的版本。
        to: String,
        /// 删不掉、留着的旧版目录（施工 UP-8：下一次升级时再删）。
        left: Option<PathBuf>,
    },
    /// 安装脚本装的，可是程序不在版本目录里（rc.5 的安装脚本平铺在安装目录下，施工 UP-8）：请重跑安装脚本。
    FlatLayout,
    /// `--rollback` 只给安装脚本装的（施工 UP-8）。
    NoRollback,
    /// `--rollback`：没有比现在（这一版）旧的版本可以回退。
    NoPrevious(String),
    /// `--rollback` 回退好了：从哪一版到哪一版。
    RolledBack {
        /// 回退之前的版本。
        from: String,
        /// 回退到的版本。
        to: String,
    },
}

impl Said {
    /// 退出码：升好了、装好了、已经是最新的、看过了、照包管理器升、只说下载地址的是 0；别的 1（`cli/main.md`「退出码」）。
    pub(crate) fn code(&self) -> u8 {
        match self {
            Said::Upgraded { .. }
            | Said::Installed { .. }
            | Said::MsiStarted(_)
            | Said::RolledBack { .. }
            | Said::AppReplaced { .. }
            | Said::Checked(_)
            | Said::UpToDate(_)
            | Said::PackageManager(..)
            | Said::Unmarked(_) => exit::OK,
            _ => exit::ERROR,
        }
    }
}

/// 跑一次 `miyu upgrade`：照界面语言说，交回退出码。
pub fn upgrade(args: Upgrade) -> ExitCode {
    let language = language::current();
    let said = real(&args, language);
    say(language, &said);
    // MSI 的安装程序装好以后自己打开托盘（`AUTOLAUNCHAPP`），这里再开会撞上它停旧进程。
    if args.reopen && !matches!(said, Said::MsiStarted(_)) {
        reopen::tray();
    }
    ExitCode::from(said.code())
}

/// 真的那一趟：真的程序位置、网络、编进来的公钥、真的文件。
fn real(args: &Upgrade, language: Language) -> Said {
    let exe = match std::env::current_exe().and_then(|exe| exe.canonicalize()) {
        Ok(exe) => exe,
        Err(error) => return Said::Failed("locate".to_string(), error.to_string()),
    };
    let net = match net::Real::new() {
        Ok(net) => net,
        Err(why) => return Said::Failed("network".to_string(), why),
    };
    let Some(current) = plan::Version::parse(env!("CARGO_PKG_VERSION")) else {
        return Said::Failed("version".to_string(), env!("CARGO_PKG_VERSION").to_string());
    };
    let mut ask = |from: &plan::Version, to: &plan::Version| {
        asked(
            &mut io::stdin().lock(),
            &language.upgrade_question(&from.to_string(), &to.to_string()),
        )
    };
    let mut step = |step: Step| {
        if writeln!(io::stdout(), "{}", language.upgrade_step(&step)).is_err() {
            // 输出关了：没有别处可说。
        }
    };
    let mut rename = |from: &Path, to: &Path| std::fs::rename(from, to);
    let mut point = |top: &Path, version: &str| releases::point(top, version);
    let host = system::Real;
    let mut world = flow::World {
        exe,
        net: &net,
        keys: miyu_source::sign::release(),
        target: miyu_config::package::Target::here().map(miyu_config::package::Target::as_str),
        exe_suffix: std::env::consts::EXE_SUFFIX,
        current,
        version_of: &version_of,
        ask: &mut ask,
        step: &mut step,
        rename: &mut rename,
        point: &mut point,
        host: &host,
        temp: std::env::temp_dir(),
        language,
    };
    flow::run(args, &mut world)
}

/// 问一句、读一行：空的、`y`、`yes` 是升，别的不升，标准输入关着的是没得答。
fn asked(input: &mut dyn BufRead, question: &str) -> Answer {
    let mut out = io::stdout();
    if write!(out, "{question}")
        .and_then(|()| out.flush())
        .is_err()
    {
        // 输出关了：照样读答。
    }
    let mut answer = String::new();
    match input.read_line(&mut answer) {
        Ok(0) | Err(_) => Answer::Closed,
        Ok(_) => match answer.trim().to_lowercase().as_str() {
            "" | "y" | "yes" => Answer::Yes,
            _ => Answer::No,
        },
    }
}

/// 跑新版的 `<程序> --version`，交回它印的。
fn version_of(program: &Path) -> Result<String, String> {
    let done = std::process::Command::new(program)
        .arg("--version")
        .output()
        .map_err(|error| error.to_string())?;
    match done.status.success() {
        true => Ok(String::from_utf8_lossy(&done.stdout).into_owned()),
        false => Err(format!("{}", done.status)),
    }
}

/// 说出来：成了的在标准输出上，没成的在标准错误上；`--check --format json` 的是一行 JSON。
fn say(language: Language, said: &Said) {
    let text: String = match said {
        Said::Checked(checked) if checked.json => format!("{}\n", checked.json_line()),
        _ => language
            .upgrade(said)
            .iter()
            .map(|line| format!("{line}\n"))
            .collect(),
    };
    let written = match said.code() {
        exit::OK => io::stdout().write_all(text.as_bytes()),
        _ => io::stderr().write_all(text.as_bytes()),
    };
    if written.is_err() {
        // 输出关了：没有别处可说。
    }
}
