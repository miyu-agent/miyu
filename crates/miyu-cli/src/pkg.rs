//! `miyu pkg`（`internal/blueprint/cli/pkg.md`，施工 T-3）：在终端里列出软件包、从一份清单装、把卸掉的出厂的装回来、卸掉、启用、
//! 停用（施工 PK-12）；看一个包的信息、装了哪些文件、一个文件归哪个包、装好的文件改没改（施工 F-8 下）。连上核心（照
//! `miyu memory`：没在跑就拉起来），发 `package.*`（`protocol.md`），照回应印一句或者一行一个。pacman 的 `-U`、`-R`、`-Q`、
//! `-Qi`、`-Ql`、`-Qo`、`-Qk` 当别名也认。
//!
//! 做成了退出码 0；核心拒的照核心的原话印在标准错误上（清单装不上的照 `data` 说哪里不对），退出码 1；`owns` 哪个包都没有的、
//! `check` 查出改了少了的也是 1（照 pacman）；参数写错的 2，由 clap 管。

mod approve;
mod confirm;
mod group;
mod info;
mod install;
mod open;
mod pack;
mod page;
mod path;
mod progress;
mod query;
mod session;
mod shown;
mod source;
mod summary;
mod switch;
mod upgrade;

/// 多少字节写成给人看的（`miyu kb list <库>` 也用，施工 K-10）。
pub(crate) use query::size;

use std::io::{self, BufRead, Write};
use std::process::{Command, ExitCode};

use clap::{Args, Subcommand};
use serde_json::{Value, json};

use miyu_ipc::Connection;
use miyu_store::env::Env;
use miyu_store::root::DataRoot;

use crate::ask::Format;
use crate::diagnostic::{self, Problem};
use crate::exit;
use crate::language::{self, Language};
use crate::link;
use crate::rpc::Rpc;
use crate::shown::say;
use crate::startup::connect_or_start;
use path::{installing, joined};
pub use source::SyncFlags;

/// `miyu pkg` 的参数。给人看的说明在帮助页里（[`crate::help`]），这里的注释只给读代码的人看。
#[derive(Debug, Clone, Args)]
pub struct Pkg {
    /// 哪个子命令；不写的是 `list`。
    #[command(subcommand)]
    pub command: Option<PkgCommand>,
    /// `list`、`info`、`files`、`owns`、`check`、`enable`、`disable` 输出的格式。
    #[arg(long, global = true, value_enum, default_value_t = Format::Text)]
    pub format: Format,
    /// 装、卸之前不问（施工 F-8 下补），启用时要批能力也不问（施工 PK-12）；`--noconfirm` 是 pacman 的写法。
    #[arg(long, visible_alias = "noconfirm", global = true)]
    pub yes: bool,
}

/// `miyu pkg` 的子命令。
#[derive(Debug, Clone, Subcommand)]
pub enum PkgCommand {
    /// 列出来，照编号。
    List,
    /// 装：一份清单的路径（带 `/`、`\` 或者以 `.toml` 结尾的），或者卸掉了的出厂的包的编号。pacman 的 `-U`。
    #[command(short_flag = 'U')]
    Install {
        /// 装哪一份。
        what: String,
    },
    /// 启用（施工 PK-12）：照写的先后一个一个启用。
    Enable {
        /// 启用哪几个。
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// 停用（施工 PK-12）。
    Disable {
        /// 停用哪几个。
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// 卸掉。pacman 的 `-R`。
    #[command(short_flag = 'R')]
    Remove {
        /// 卸哪一个。
        package: String,
        /// 连配置目录 `etc/<编号>/` 一起删（施工 PK-5）；不写的留下，照 pacman。`-n` 是 pacman `-Rn` 的写法。
        #[arg(long, short = 'n')]
        purge: bool,
    },
    /// 移除受管覆盖副本，恢复出厂版（施工 IR-2）。
    Reset {
        /// 恢复哪一个。
        package: String,
    },
    /// 把一个包文件夹打成 `.miyu`（施工 G-1）：不连核心。
    Pack {
        /// 哪个文件夹，相对的照现在的目录算。
        folder: String,
        /// 打给哪一种系统：清单写了 `targets` 的必须挑一种。
        #[arg(long)]
        target: Option<String>,
        /// 写到哪个目录；不写的是现在的目录。
        #[arg(long, short = 'o')]
        out: Option<String>,
    },
    /// 一个包的信息。
    Info {
        /// 哪一个：编号，或者包目录、包文件的路径（施工 IN-4，认法同 `install`）。
        package: String,
        /// 查哪一处（施工 IN-2）：`-Si` 只查软件源，`-Qi` 只查装着的，`info` 不写、交给核心先查装着的。
        #[arg(skip)]
        source: Option<bool>,
    },
    /// 一个包装了哪些文件。
    Files {
        /// 哪一个。
        package: String,
    },
    /// 一个文件归哪个包。
    Owns {
        /// 哪个文件，相对的照现在的目录算。
        path: String,
    },
    /// 装好的文件改没改；不写的是数据根里记了的全部。
    Check {
        /// 只查哪一个。
        package: Option<String>,
    },
    /// 用浏览器打开一个包的后台页（施工 BP-2）：不用装网页。
    Page {
        /// 哪一个。
        package: String,
        /// 只印网址、不开浏览器（同 `miyu web --print`）。
        #[arg(long)]
        print: bool,
    },
    /// 从软件源拿新的索引（施工 G-3 上）。
    Update,
    /// 清掉缓存里不是装着那一版的包文件（施工 G-4 下）。
    Clean,
    /// 照软件源升级装着的包（施工 G-5）。
    Upgrade,
    /// 在软件源里搜（施工 G-3 下）：几个词都得有；不写的列出全部。
    Search {
        /// 搜什么。
        words: Vec<String>,
    },
    /// pacman 的 `-S`：`-y` 是 `update`，`-s` 是 `search`（`-Sys` 先拿再搜），`-c` 是 `clean`，`-i` 是只查软件源的 `info`，只带编号的是从软件源装。帮助页里写，clap 的列表里不列。
    #[command(short_flag = 'S', hide = true)]
    Sync(SyncFlags),
    /// pacman 的 `-Q`：不带别的是 `list`，`-i` 是 `info`，`-l` 是 `files`，`-o` 是 `owns`，`-k` 是 `check`。帮助页里写，
    /// clap 的列表里不列。
    #[command(short_flag = 'Q', hide = true)]
    Query(Query),
}

/// `-Q` 后面接的：几个字母最多一个，`-i`、`-l`、`-o` 要接一个包或者路径。
#[derive(Debug, Clone, Args)]
pub struct Query {
    /// `-Qi`：`info`。
    #[arg(short = 'i', group = "query", requires = "target")]
    info: bool,
    /// `-Ql`：`files`。
    #[arg(short = 'l', group = "query", requires = "target")]
    files: bool,
    /// `-Qo`：`owns`。
    #[arg(short = 'o', group = "query", requires = "target")]
    owns: bool,
    /// `-Qk`：`check`。
    #[arg(short = 'k', group = "query")]
    check: bool,
    /// 包的编号，`-Qo` 的是路径。
    #[arg(requires = "query")]
    target: Option<String>,
}

impl PkgCommand {
    /// pacman 的写法换成正式的子命令：`-Si`、`-Qi` 是只查软件源、只查装着的 `info`（施工 IN-2）。
    fn plain(self) -> PkgCommand {
        let query = match self {
            PkgCommand::Query(query) => query,
            PkgCommand::Sync(flags) => return flags.plain(),
            other => return other,
        };
        let target = query.target.unwrap_or_default();
        match (query.info, query.files, query.owns, query.check) {
            (true, ..) => PkgCommand::Info {
                package: target,
                source: Some(false),
            },
            (_, true, ..) => PkgCommand::Files { package: target },
            (_, _, true, _) => PkgCommand::Owns { path: target },
            (.., true) => PkgCommand::Check {
                package: (!target.is_empty()).then_some(target),
            },
            _ => PkgCommand::List,
        }
    }
}

/// 这一次做什么，照哪种语言说，相对的路径照哪个目录算。
#[derive(Debug, Clone)]
pub struct PkgPlan {
    /// 读好的参数。
    pub args: Pkg,
    /// 界面语言。
    pub language: Language,
    /// 现在的工作目录：`install` 写的相对路径照它换成绝对的（核心只收绝对的）。
    pub cwd: std::path::PathBuf,
    /// 标准错误是终端的：多宽（装包的进度条照它画，施工 IN-3）；不是终端的没有，只印行。
    pub terminal: Option<usize>,
}

/// 跑一次 `miyu pkg`，交回退出码。`start` 给出拉起核心的命令：主程序自己加上 `core`。
pub fn pkg(args: Pkg, start: impl Fn() -> Command) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => return ExitCode::from(diagnostic::fail(error.to_string())),
    };
    ExitCode::from(runtime.block_on(run(args, start)))
}

/// 在运行时里：找数据根、连上核心、照子命令做。`pack` 不连核心，也不碰数据根（作者的 CI 上没有，施工 G-7）。
async fn run(args: Pkg, start: impl Fn() -> Command) -> u8 {
    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => return diagnostic::fail(error.to_string()),
    };
    if let Some(PkgCommand::Pack {
        folder,
        target,
        out,
    }) = &args.command
    {
        let wanted = pack::Wanted {
            folder,
            target: target.as_deref(),
            out: out.as_deref(),
        };
        let json = args.format == Format::Json;
        let streams = (
            &mut io::stdout() as &mut dyn Write,
            &mut io::stderr() as &mut dyn Write,
        );
        return pack::pack(&wanted, &cwd, &language::current(), json, streams);
    }
    // 会话里的（施工 BS-1 中下）：经通道，不连核心的协议。
    if std::env::var_os(crate::call::SOCK).is_some() {
        return session::run(&args, &cwd);
    }
    let env = Env::current();
    let root = match DataRoot::locate(&env) {
        Ok(root) => root,
        Err(error) => return diagnostic::fail(crate::startup::spoken(&error)),
    };
    if let Err(error) = root.prepare() {
        return diagnostic::fail(crate::startup::spoken(&error));
    }
    let connected = connect_or_start(&root, start)
        .await
        .map_err(|error| crate::startup::spoken(&error));
    let (connection, token) = match connected {
        Ok(connected) => connected,
        Err(reason) => return diagnostic::fail(&reason),
    };
    let plan = PkgPlan {
        args,
        language: language::current(),
        cwd,
        terminal: progress::terminal(),
    };
    pkg_on(
        connection,
        &token,
        &plan,
        &mut io::stdin().lock(),
        &mut io::stdout(),
        &mut io::stderr(),
    )
    .await
}

/// 在一条连上了的连接上做一次：握手、照子命令发、印，交回退出码；装、卸之前问的答从 `input` 读，印的写在 `out`，出错的写在
/// `err`。测试照它在进程里走一遍。
pub async fn pkg_on(
    connection: Connection,
    token: &str,
    plan: &PkgPlan,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut rpc = Rpc::new(connection, "pkg");
    let language = &plan.language;
    if let Err(code) = link::hello(&mut rpc, token, language, false, err).await {
        return code;
    }
    match act(&mut rpc, plan, (input, out, err)).await {
        Ok(()) => exit::OK,
        Err(code) => code,
    }
}

/// 照子命令发 `package.*`，照回应印。
async fn act(
    rpc: &mut Rpc,
    plan: &PkgPlan,
    (input, out, err): (&mut dyn BufRead, &mut dyn Write, &mut dyn Write),
) -> Result<(), u8> {
    let language = &plan.language;
    let json = plan.args.format == Format::Json;
    match plan
        .args
        .command
        .clone()
        .unwrap_or(PkgCommand::List)
        .plain()
    {
        PkgCommand::List | PkgCommand::Query(_) => {
            let result = ask(rpc, "package.list", json!({}), language, err).await?;
            shown::print(&result, plan, out);
            Ok(())
        }
        PkgCommand::Install { what } => {
            let params = installing(&what, &plan.cwd);
            install::run(rpc, plan, (params, &what), (input, out, err)).await
        }
        PkgCommand::Remove { package, purge } => {
            group::remove(rpc, plan, (&package, purge), (input, out, err)).await
        }
        PkgCommand::Reset { package } => switch::reset(rpc, plan, &package, (out, err)).await,
        PkgCommand::Enable { packages } => {
            switch::enable(rpc, plan, &packages, (input, out, err)).await
        }
        PkgCommand::Disable { packages } => switch::disable(rpc, plan, &packages, (out, err)).await,
        PkgCommand::Info { package, source } => {
            info::show(rpc, plan, (&package, source), (out, err)).await
        }
        PkgCommand::Files { package } => {
            let params = json!({"package": package});
            let files = ask(rpc, "package.files", params, language, err).await?;
            match json {
                true => say(out, &files.to_string()),
                false => lines(out, query::files(&package, &files)),
            }
            Ok(())
        }
        PkgCommand::Owns { path } => {
            let path = joined(&plan.cwd, &path);
            let params = json!({"path": path});
            let owned = ask(rpc, "package.owns", params, language, err).await?;
            let shown = path.display().to_string();
            match (json, query::owner(&shown, &owned, language)) {
                (true, found) => {
                    say(out, &owned.to_string());
                    found.map(drop).ok_or(exit::ERROR)
                }
                (false, Some(line)) => {
                    say(out, &line);
                    Ok(())
                }
                (false, None) => {
                    diagnostic::error(err, *language, &language.owned_by_none(&shown));
                    Err(exit::ERROR)
                }
            }
        }
        PkgCommand::Check { package } => {
            let params = package.map_or_else(|| json!({}), |package| json!({"package": package}));
            let checked = ask(rpc, "package.check", params, language, err).await?;
            let (rows, broken) = query::checked(&checked, language);
            match json {
                true => say(out, &checked.to_string()),
                false => lines(out, rows),
            }
            if broken { Err(exit::ERROR) } else { Ok(()) }
        }
        PkgCommand::Page { package, print } => {
            page::open(rpc, language, (&package, print), (out, err)).await
        }
        PkgCommand::Update => source::update(rpc, language, json, (out, err)).await,
        PkgCommand::Search { words } => {
            source::search(rpc, &words.join(" "), language, json, (out, err)).await
        }
        PkgCommand::Upgrade => upgrade::run(rpc, plan, (input, out, err)).await,
        PkgCommand::Sync(flags) if flags.upgrade() => {
            if flags.refresh() {
                source::update(rpc, language, json, (out, err)).await?;
            }
            upgrade::run(rpc, plan, (input, out, err)).await
        }
        PkgCommand::Sync(flags) => match flags.installs() {
            Some(ids) => {
                if flags.refresh() {
                    source::update(rpc, language, json, (out, err)).await?;
                }
                for id in ids {
                    let params = json!({"source": id});
                    install::run(rpc, plan, (params, id), (input, out, err)).await?;
                }
                Ok(())
            }
            None => source::pacman(rpc, flags, language, json, (out, err)).await,
        },
        PkgCommand::Clean => source::clean(rpc, language, json, (out, err)).await,
        // 平常在连核心之前就做了（[`run`]）；经连接走到这里的照样在本机打。
        PkgCommand::Pack {
            folder,
            target,
            out: dir,
        } => {
            let wanted = pack::Wanted {
                folder: &folder,
                target: target.as_deref(),
                out: dir.as_deref(),
            };
            match pack::pack(&wanted, &plan.cwd, language, json, (out, err)) {
                exit::OK => Ok(()),
                code => Err(code),
            }
        }
    }
}

/// 发一条请求；被拒绝的照 [`refused`] 说。
async fn ask(
    rpc: &mut Rpc,
    method: &str,
    params: Value,
    language: &Language,
    err: &mut dyn Write,
) -> Result<Value, u8> {
    ask_about(rpc, (method, params, None), language, err).await
}

/// 同 [`ask`]，装的时候带上装的是什么（`what`，照人写的原样）：清单装不上、撞了名的报错里说「无法安装 `what`」。
async fn ask_about(
    rpc: &mut Rpc,
    (method, params, what): (&str, Value, Option<&str>),
    language: &Language,
    err: &mut dyn Write,
) -> Result<Value, u8> {
    match link::answer(rpc, method, params, language, err).await? {
        Ok(result) => Ok(result),
        Err(error) => {
            for problem in refused(&error, what, language) {
                diagnostic::error(err, *language, &problem);
            }
            Err(exit::ERROR)
        }
    }
}

/// 同一条请求，只看一眼（`preview`，施工 F-8 下补）。
fn previewed(params: &Value) -> Value {
    let mut params = params.clone();
    params["preview"] = json!(true);
    params
}

/// 一行一行印。
fn lines(out: &mut dyn Write, rows: Vec<String>) {
    for row in rows {
        say(out, &row);
    }
}

/// 被拒绝时说的：清单装不上的照 `data` 说哪里不对、第几行（核心的原话是给程序看的，说的是去 `data` 里看）；和装着的包冲突的
/// 一处一条（施工 F-8 六补）；别的照核心的原话。`what` 是装的是什么（不是装的没有）。
fn refused(error: &Value, what: Option<&str>, language: &Language) -> Vec<Problem> {
    let data = &error["data"];
    match (data["reason"].as_str(), data["problem"].as_str()) {
        (Some("package_invalid"), Some(problem)) => {
            vec![language.cannot_install(what, problem, data["line"].as_u64())]
        }
        (Some("package_conflict"), _) => language.conflicting(
            what,
            data["conflicts"].as_array().map_or(&[], Vec::as_slice),
        ),
        _ => vec![language.refused(error["message"].as_str().unwrap_or_default())],
    }
}

fn package_of(result: &Value) -> &str {
    result["package"].as_str().unwrap_or_default()
}

#[cfg(test)]
mod tests;
