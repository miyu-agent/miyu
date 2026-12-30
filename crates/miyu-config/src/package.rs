//! 软件包清单的读法（施工 9-1 上，`internal/blueprint/packages.md`「清单的格式」，`05-内核接口.md` 第二节）：一份 TOML 读成
//! [`Manifest`]。只收图纸上的几张表、几个键，不认识的报错，免得写错了没人知道；报第一处，带代码、第几行、英文一句。
//! `[settings]` 的读法在 `settings.rs`（施工 9-1 下）。纯逻辑，不碰磁盘：在哪找、两层怎么认在 `miyu-store`。

use std::fmt;

use toml_edit::{Document, Item};

use crate::phrases::Phrases;

mod after;
mod capability;
mod code;
mod command;
mod content;
mod credits;
mod depend;
mod driver;
pub mod enabled;
mod export;
mod features;
mod fields;
pub mod groups;
mod guard;
mod kinds;
mod links;
mod look;
mod mcp;
mod need;
mod program;
mod provider;
mod provider_key;
mod purpose;
mod reader;
mod reserved;
mod search;
mod semver;
pub mod settings;
mod side;
mod slash;
mod status_words;
mod system;
mod target;
mod theme;
mod version;
mod web;
mod widget;

pub use after::After;
pub use capability::Capability;
pub use code::Code;
pub use content::Content;
pub use depend::Dependency;
pub use driver::{DriverCache, DriverDecl, DriverKey, HOSTED_NAME_BYTES, driver_name};
pub use export::{Export, under};
pub use features::Feature;
pub use guard::{ACCESS as GUARD_ACCESS, Guard};
pub use links::{Connection, Worker};
pub use look::{LOGO_MAX_BYTES, LOGO_MAX_SIDE, Mascot, Page};
pub use mcp::{
    EnvValue, McpServer, Reach, TIMEOUT_DEFAULT as MCP_TIMEOUT_DEFAULT,
    configured as configured_mcp, venues_fit,
};
pub use need::Need;
pub use program::{Check, Command, Pages, Process, Start};
pub use provider::ProviderDecl;
pub use provider_key::ProviderKey;
pub use purpose::{UsagePurpose, purpose_written};
pub use reserved::{RESERVED, reserved_id};
pub use search::{SEARCH_SOURCE, SearchSource};
pub use settings::{Choice, Section, Setting, SettingKind, SettingRef, ShownWhen};
pub use side::{SIDE_TIERS, SideRequest};
pub use slash::{Access, SlashCommand};
pub use status_words::{
    LIST_WORDS as STATUS_LIST_WORDS, Lexicon, StatusTier, StatusWords, TIERS as STATUS_TIERS,
    WORD_CHARS as STATUS_WORD_CHARS,
};
pub use system::{System, fits_here};
pub use target::Target;
pub use theme::Theme;
pub use version::{maybe_newer, needs_newer, version_cmp, wanted as wanted_miyu};
pub use widget::{MOST as WIDGETS_MOST, Place as WidgetPlace, Widget};

use reader::{Reader, line_of};

/// 读好的一份清单。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// 什么样的包：照带的表认（施工 F-8 上补，清单不写种类）。
    pub kind: PackageKind,
    /// 版本，给人看的字；没写的没有。
    pub version: Option<String>,
    /// 说得了的协议主版本 `[最低, 最高]`，和握手一样；吉祥物包不说协议，没有（施工 F-7）。
    pub protocol: Option<[u32; 2]>,
    /// 名字。
    pub name: Phrases,
    /// 一句说明；没写的是空的。
    pub summary: Phrases,
    /// 给 `miyu` 加的子命令（9-2 转交，施工 F-13 起能加几个）：照写的先后，第一个的程序是包的程序（[`Manifest::command`]）。
    pub commands: Vec<Command>,
    /// 核心怎么拉起它（`kind = "process"`，9-4）。
    pub process: Option<Process>,
    /// 界面认的页、页面文件在哪（`kind = "ui"`）。
    pub ui: Option<Pages>,
    /// `miyu check` 怎么查它自己的文件（9-2 跑）。
    pub check: Option<Check>,
    /// 配置键、扩展记的事件种类的前缀（施工 PN-1，设计 48 第二节）：没写的没有，照包编号算（[`Manifest::prefix_of`]）。
    pub prefix: Option<String>,
    /// 配置项（施工 9-1 下）：照写的先后；没有的是空的。
    pub settings: Vec<Setting>,
    /// 配置项的组（施工 SG-1，设置页上分节画）：照写的先后；没分组的是空的。
    pub sections: Vec<Section>,
    /// 引用依赖包的设置（施工 PK-11，`[settings.<名字>] from`）：照写的先后；没有的是空的。不是这个包的配置项，不进配置清单。
    pub setting_refs: Vec<SettingRef>,
    /// 在哪几个组里（施工 BS-1 上中，设计 44 第三节第 2 条）：只有内置包能写，照写的先后；没写的是空的。
    pub groups: Vec<String>,
    /// 写了的功能（施工 F-1）：没写 `[features]` 的没有，写了空表的是空的；算上照包算的那一个用 [`Manifest::features_of`]。
    pub features: Option<Vec<Feature>>,
    /// 平台接入（施工 F-1）：只有扩展包能写。
    pub connection: Option<Connection>,
    /// 依赖的包（施工 F-1，F-11 起什么种类都行）：缺了的、版本不够的（施工 PK-2）装不上、装着的不起；照写的先后。
    pub depends: Vec<Dependency>,
    /// 推荐的包（施工 F-1，F-11 起什么种类都行）：缺了照装、照起，少一部分本事。
    pub recommends: Vec<Dependency>,
    /// 小程序怎么拉起（`kind = "worker"`，施工 F-1）。
    pub worker: Option<Worker>,
    /// 图标（施工 F-6 上）：Lucide 的图标名，只查过写法；没写的没有。
    pub icon: Option<String>,
    /// 包自带的图标（施工 F-18 上，`[package] logo`）：包目录里一张 PNG 或 WebP 的相对路径；有它的头用图，没有的照 `icon`。
    /// 只查写法，图本身在不在、合不合上限由核心查（`packages/status.rs` 的 `logo_problem`）。没写的没有。
    pub logo: Option<String>,
    /// 软件后台页（施工 F-6 上）：包目录里的子目录，或者程序自己起的页面服务（施工 BP-1）；没写的没有。
    pub page: Option<Page>,
    /// 托盘入口（施工 TR-2，`[tray] name`）：托盘菜单里打开这个包的后台页的那一行，分语言；只有写了 `[page]` 的才有，没写的没有。
    pub tray: Option<Phrases>,
    /// 吉祥物（`kind = "mascot"`，施工 F-7）：模型文件在包目录里的相对路径。
    pub mascot: Option<Mascot>,
    /// 外观（`[theme]`，施工 F-16，TH-1 起分终端、网页两样）：只有外观包（`kind = "theme"`）能写。
    pub theme: Option<Theme>,
    /// 带的网页部分（施工 WB-2，`[web] dir`）：包目录里的相对目录，里面是一个普通的网页包；外观包以外的种类都能写，没写的没有。
    pub web: Option<String>,
    /// 带的词（施工 RW-1，`[status_words]`）：运行状态行轮换的词，按语言、按档；外观包以外的种类都能写，没写的没有。
    pub status_words: Option<StatusWords>,
    /// 带的 MCP 服务（施工 X-2，`[[mcp]]`）：照写的先后；没有的是空的。只有扩展包、`bundle` 能写。
    pub mcp: Vec<McpServer>,
    /// 声明的斜杠命令（施工 X-14 下，`[[slash]]`）：交给包的程序办；照写的先后，没有的是空的。只有扩展包能写。
    pub slash: Vec<SlashCommand>,
    /// 登记的旁路请求（施工 Q-3，`[[side]]`）：照写的先后，没有的是空的。只有扩展包能写。
    pub side: Vec<SideRequest>,
    /// 声明的用量用途（施工 UP-3，`[[purpose]]`）：照写的先后，没有的是空的。只有扩展包能写。
    pub purposes: Vec<UsagePurpose>,
    /// 声明的搜索来源（施工 N-5，`[[search]]`）：照写的先后，没有的是空的。只有扩展包能写。
    pub search: Vec<SearchSource>,
    /// 提供的模型驱动（施工 MD-1，`[[driver]]`）：照写的先后，没有的是空的。只有扩展包能写，要声明 `model.driver`。
    pub drivers: Vec<DriverDecl>,
    /// 自带的模型供应商（施工 PV-4，`[providers.<编号>]`）：照编号的先后，没有的是空的。扩展包、`bundle` 能写。
    pub providers: Vec<ProviderDecl>,
    /// 要哪一家供应商的 key（施工 PK-1，`[provider_key]`）：没写的没有。只有扩展包能写，要声明 `provider.key`。
    pub provider_key: Option<ProviderKey>,
    /// 界面块（施工 X-15 上，`[[widget]]`）：照写的先后，没有的是空的。只有扩展包能写。
    pub widgets: Vec<Widget>,
    /// 守卫（施工 HK-1，`[guard]`）：工具调用前问它的那几种调用；没写的没有。只有扩展包能写，要声明 `tool.guard`。
    pub guard: Option<Guard>,
    /// 工具调用后的通知（施工 HK-2，`[after]`）：收哪几种调用的 `tool.after`；没写的没有。只有扩展包能写，要声明 `events.read`。
    pub after: Option<After>,
    /// 对外给什么（施工 X-18，`[export]`；BUS-1 加总线的 `provides`、`plugs`）：只有扩展包能写，没写的是空的。
    pub export: Export,
    /// 给别的包带的内容（施工 X-22，`[content.<包>] dir`）：照包的编号排；只有 `bundle`、扩展包能写，没写的是空的。
    pub content: Vec<Content>,
    /// 要这个地方有什么才有用（施工 X-25，`[package] needs`）：照 [`Need`] 的先后，没写的是空的。
    pub needs: Vec<Need>,
    /// 能装在哪几种系统上（施工 G-1，`[package] targets`）：照 [`Target::ALL`] 的先后；没写的是空的，哪种都能装。
    pub targets: Vec<Target>,
    /// 支持哪几种系统（施工 PL-2，`[package] systems`）：照 [`System::ALL`] 的先后；没写的是空的，照 `targets` 算（[`fits_here`]）。
    pub systems: Vec<System>,
    /// 作者（施工 F-12，`[package] author`）：没写的没有。
    pub author: Option<String>,
    /// 上游：这个包的源码仓库，`https://` 开头（施工 F-12，`[package] upstream`）：没写的没有。
    pub upstream: Option<String>,
    /// 许可证（施工 PV-3，`[package] license`）：作者写的原样（建议 SPDX 表达式，不查），去掉前后空白；没写的没有。
    pub license: Option<String>,
}

impl Manifest {
    /// 编号是 `id` 的这个包的前缀（施工 PN-1，设计 48 第二节）：写了 `[package] prefix` 的照写的，没写的是包编号。包声明的配置项
    /// 的键是 `<前缀>.<名字>`，扩展记的事件种类是 `ext.<前缀>.<名字>`。
    pub fn prefix_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.prefix.as_deref().unwrap_or(id)
    }
}

/// 包的种类：只说它跑在哪（设计 `30-插件框架.md` 第二节）；施工 F-8 上补起照带的表认（`kinds::of`），清单不写。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    /// 界面：有人看着用，自己起来、经本机套接字连核心。
    Ui,
    /// 核心拉起、经标准输入输出说协议的扩展（9-4），通讯平台的接入也是这一种。
    Process,
    /// 内置（施工 F-1）：代码编在核心里，装的是清单和它的资源。
    Builtin,
    /// 小程序（施工 F-1）：核心按需拉起、空闲退出，说它自己的协议。
    Worker,
    /// 吉祥物（施工 F-7）：只有数据，终端照它画；不说协议、不跑程序、没有开关和配置项。
    Mascot,
    /// 终端的主题（施工 F-16）：同吉祥物只有数据，终端照它画框线、记号、留白；选哪个是终端自己的配置项。
    Theme,
    /// 一组东西、不带程序（施工 X-2，设计 `31-软件包.md` 第二节第 1 条）：MCP 服务（`[[mcp]]`）、技能、脚本（包文件夹里的
    /// `skills/`、`scripts/`，施工 X-13 上）。不说协议；带了服务的开关同扩展，默认关着；不带服务的没有开关（技能、脚本照预设开关）。
    Bundle,
}

impl PackageKind {
    /// 清单、协议上的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            PackageKind::Ui => "ui",
            PackageKind::Process => "process",
            PackageKind::Builtin => "builtin",
            PackageKind::Worker => "worker",
            PackageKind::Mascot => "mascot",
            PackageKind::Theme => "theme",
            PackageKind::Bundle => "bundle",
        }
    }
}

/// 读不成：第几行（整份的没有）、代码、换进给人看的那一句的那一格、英文一句。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// 第几行，从 1 数；整份的（缺了 `[package]`）没有。
    pub line: Option<usize>,
    /// 代码。
    pub code: Code,
    /// 换进给人看的那一句的那一格：哪个键、写错的值。
    pub detail: String,
    /// 英文一句，协议和运行日志用。
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// 照正在跑的这一版 Miyu `running` 读一份清单（施工 X-31）：清单 `[package] miyu` 要更新的 Miyu 的，先报 `needs_newer_miyu`，
/// 不再往下读（不然新版本加的格在这里都是不认识的键）；给得了的照 [`read`]。装包、读装了的包用它；打包、软件源收录不比，用
/// [`read`]。
///
/// # Errors
///
/// 要更新的 Miyu；别的同 [`read`]。
pub fn read_for(text: &str, running: &str) -> Result<Manifest, Problem> {
    version::required(text, running)?;
    read(text)
}

/// 读一份清单，不比 `[package] miyu`（只查它的写法）。
///
/// # Errors
///
/// 读不成 TOML、少了必写的、写错了的，交回第一处。
pub fn read(text: &str) -> Result<Manifest, Problem> {
    let document = Document::parse(text).map_err(|error| Problem {
        line: error.span().map(|span| line_of(text, span.start)),
        code: Code::Syntax,
        detail: error.message().trim().to_string(),
        message: error.message().trim().to_string(),
    })?;
    let reader = Reader { text };
    let root = document.as_table();
    for (key, item) in root.iter() {
        if !fields::known_table(key) {
            return Err(reader.problem(
                Some(item),
                Code::UnknownTable,
                key,
                format!("unknown table [{key}]"),
            ));
        }
        // `[[mcp]]`、`[[slash]]`、`[[widget]]`、`[[side]]`、`[[purpose]]` 是一串表（施工 X-2、X-14 下、X-15 上、Q-3、UP-3）：写成别的样子的由各自的模块
        // 报。`command` 一张、一串都行（施工 F-13）。
        if !item.is_table_like()
            && !(matches!(
                key,
                "mcp" | "slash" | "search" | "driver" | "widget" | "side" | "purpose" | "command"
            ) && item.is_array_of_tables())
        {
            return Err(reader.problem(
                Some(item),
                Code::NotATable,
                key,
                format!("{key} must be a table"),
            ));
        }
    }
    let Some(package) = root.get("package").and_then(Item::as_table_like) else {
        return Err(reader.problem(
            None,
            Code::MissingKey,
            "package",
            "the [package] table is missing".to_string(),
        ));
    };
    let kind = kinds::of(&reader, root)?;
    let head = reader.package(package, &root["package"], kind)?;
    for (key, item) in root.iter() {
        reader.belongs(kind, key, item)?;
    }
    let commands = command::read(&reader, root.get("command"))?;
    let command = commands.first();
    let process = match root.get("process").and_then(Item::as_table_like) {
        Some(table) => {
            reader.needs_command(command, "process", &root["process"])?;
            Some(reader.process(table)?)
        }
        None => None,
    };
    let ui = match root.get("ui").and_then(Item::as_table_like) {
        Some(table) => Some(reader.pages(table)?),
        None => None,
    };
    let check = match root.get("check").and_then(Item::as_table_like) {
        Some(table) => {
            reader.needs_command(command, "check", &root["check"])?;
            reader.only(table, "check", fields::CHECK)?;
            Some(Check {
                args: reader.texts(table, "check", "args")?,
            })
        }
        None => None,
    };
    let settings::Declared {
        settings,
        sections,
        refs: setting_refs,
    } = match root.get("settings") {
        Some(node) => settings::read(&reader, node)?,
        None => settings::Declared::default(),
    };
    let features = match root.get("features") {
        Some(node) => Some(features::read(&reader, node)?),
        None => None,
    };
    let connection = match root.get("connection").and_then(Item::as_table_like) {
        Some(table) => Some(links::connection(&reader, table, &root["connection"])?),
        None => None,
    };
    let [depends, recommends] = ["depends", "recommends"].map(|name| {
        root.get(name)
            .and_then(Item::as_table_like)
            .map_or(Ok(Vec::new()), |table| {
                links::dependencies(&reader, table, name)
            })
    });
    let depends = depends?;
    settings::needs_depends(&setting_refs, &depends)?;
    let worker = match root.get("worker").and_then(Item::as_table_like) {
        Some(table) => Some(links::worker(&reader, table, &root["worker"])?),
        None => None,
    };
    if let Some(table) = root.get("builtin").and_then(Item::as_table_like) {
        reader.only(table, "builtin", &[])?;
    }
    let page = match root.get("page").and_then(Item::as_table_like) {
        Some(table) => Some(look::page(&reader, table, &root["page"], kind)?),
        None => None,
    };
    let tray = match root.get("tray").and_then(Item::as_table_like) {
        Some(table) => Some(look::tray(&reader, table, &root["tray"], page.is_some())?),
        None => None,
    };
    let mascot = match root.get("mascot").and_then(Item::as_table_like) {
        Some(table) => Some(look::mascot(&reader, table, &root["mascot"])?),
        None => None,
    };
    let theme = match root.get("theme").and_then(Item::as_table_like) {
        Some(table) => Some(theme::read(&reader, table, &root["theme"])?),
        None => None,
    };
    let web = match root.get("web").and_then(Item::as_table_like) {
        Some(table) => Some(web::read(&reader, table, &root["web"])?),
        None => None,
    };
    let status_words = match root.get("status_words").and_then(Item::as_table_like) {
        Some(table) => Some(status_words::read(&reader, table, &root["status_words"])?),
        None => None,
    };
    let mcp = match root.get("mcp") {
        Some(node) => mcp::read(&reader, node)?,
        None => Vec::new(),
    };
    let slash = match root.get("slash") {
        Some(node) => slash::read(&reader, node)?,
        None => Vec::new(),
    };
    let side = side::read(&reader, root.get("side"))?;
    let purposes = purpose::read(&reader, root.get("purpose"))?;
    let capabilities = process
        .as_ref()
        .map_or(&[][..], |process| process.capabilities.as_slice());
    slash::needs_capability(&slash, capabilities)?;
    let search = search::read(&reader, root.get("search"))?;
    search::needs_capability(&search, capabilities)?;
    let drivers = match root.get("driver") {
        Some(node) => driver::read(&reader, node)?,
        None => Vec::new(),
    };
    driver::check(&drivers, capabilities)?;
    let providers = match root.get("providers") {
        Some(node) => provider::read(&reader, node, &drivers)?,
        None => Vec::new(),
    };
    let provider_key = provider_key::read(&reader, root.get("provider_key"), capabilities)?;
    let widgets = match root.get("widget") {
        Some(node) => widget::read(&reader, node)?,
        None => Vec::new(),
    };
    widget::check(&widgets, capabilities, &slash)?;
    let guard = guard::read(&reader, root.get("guard"), capabilities)?;
    let after = after::read(&reader, root.get("after"), capabilities)?;
    let export = match root.get("export").and_then(Item::as_table_like) {
        Some(table) => export::export(&reader, table)?,
        None => Export::default(),
    };
    let content = match root.get("content") {
        Some(node) => content::read(&reader, node)?,
        None => Vec::new(),
    };
    if process
        .as_ref()
        .is_some_and(|process| process.idle_seconds.is_some())
        && (connection.is_some() || page.is_some() || !mcp.is_empty() || !export.is_empty())
    {
        return Err(reader.problem(
            root.get("process")
                .and_then(Item::as_table_like)
                .and_then(|table| table.get("idle_seconds")),
            Code::BadProcessIdle,
            "process.idle_seconds",
            "process.idle_seconds requires a tool-only extension".to_string(),
        ));
    }
    Ok(Manifest {
        kind,
        version: head.version,
        protocol: head.protocol,
        name: head.name,
        summary: head.summary,
        commands,
        process,
        ui,
        check,
        prefix: head.prefix,
        settings,
        sections,
        setting_refs,
        groups: head.groups,
        features,
        connection,
        depends,
        recommends: recommends?,
        worker,
        icon: head.icon,
        logo: head.logo,
        page,
        tray,
        mascot,
        theme,
        web,
        status_words,
        mcp,
        slash,
        side,
        purposes,
        search,
        drivers,
        providers,
        provider_key,
        widgets,
        guard,
        after,
        export,
        content,
        needs: head.needs,
        targets: head.targets,
        systems: head.systems,
        author: head.credits.author,
        upstream: head.credits.upstream,
        license: head.credits.license,
    })
}

#[cfg(test)]
mod tests;
