//! 清单格式的真相源（施工 Y-5 末上：冻结清单格式）：清单认的每一张表、每张表认的每一格只写在这里，读的各处照它挡，作者文档
//! `docs/zh/dev/manifest.md`、`docs/en/dev/manifest.md` 由测试拿来对它。冻结以后只加不改不删：加一格、一张表要写进这里和两份作者文档，用到新
//! 写法的包在 `[package] miyu` 写上要的最低版本；改名、删格、改意思的不做（要做就是新的协议版本）。

/// 一张表：名字、认的格、作者文档里有没有。读清单的各处直接用下面的常量挡，`keys`、`for_authors` 只给对作者文档的测试读。
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "认的格由各处直接用常量挡，这两格只给对作者文档的测试读"
    )
)]
pub(super) struct Table {
    /// 表名，`[[mcp]]` 这种数组表也写 `mcp`。
    pub(super) name: &'static str,
    /// 认的格：几组拼起来（配置项照类型多几格，分开写）。
    pub(super) keys: &'static [&'static [&'static str]],
    /// 给第三方作者用的：作者文档要写全；出厂包才用的不写：`builtin`（代码编在核心里）、`ui`（终端、网页这些界面）、`worker`
    /// （小程序，只找 `miyu` 旁边的程序）。
    pub(super) for_authors: bool,
}

/// `[package]`。
pub(super) const PACKAGE: &[&str] = &[
    "version", "protocol", "name", "summary", "prefix", "groups", "icon", "logo", "needs",
    "targets", "author", "upstream", "license", "miyu", "systems",
];

/// `[command]`、`[[command]]`。
pub(super) const COMMAND: &[&str] = &["name", "program", "about", "args"];

/// `[process]`。
pub(super) const PROCESS: &[&str] = &["args", "start", "capabilities", "idle_seconds"];

/// `[ui]`：界面包。
pub(super) const UI: &[&str] = &["opens", "pages_dir"];

/// `[check]`。
pub(super) const CHECK: &[&str] = &["args"];

/// `[settings.<组>]` 自己认的几格（施工 SG-1）：组里别的格都是项。
pub(super) const SETTING_GROUP: &[&str] = &["name", "shown_when"];

/// `[settings.<名字>]` 每一项都认的几格。
pub(super) const SETTING: &[&str] = &[
    "type",
    "default",
    "layers",
    "applies",
    "name",
    "description",
    "hidden",
];

/// `type = "int"` 多的几格。
pub(super) const SETTING_INT: &[&str] = &["min", "max", "step", "slider"];

/// `type = "number"` 多的几格（施工 PC-1）。
pub(super) const SETTING_NUMBER: &[&str] = &["min", "max", "step", "slider"];

/// `type = "option"` 多的几格。
pub(super) const SETTING_OPTION: &[&str] = &["choices"];

/// `type = "text"` 多的几格。
pub(super) const SETTING_TEXT: &[&str] = &["max", "lines", "choices_from"];

/// `type = "effort"` 多的一格（施工 PC-5）：跟着哪一项。
pub(super) const SETTING_EFFORT: &[&str] = &["model"];

/// `type = "list"` 多的几格。
pub(super) const SETTING_LIST: &[&str] = &["element"];

/// `element = "record"` 多的几格（施工 PC-2）。
pub(super) const SETTING_RECORD: &[&str] = &["fields", "title"];

/// 引用依赖包的一项（施工 PK-11）：写了 `from` 的表只认这两格。
pub(super) const SETTING_REF: &[&str] = &["from", "type"];

/// `[features.<编号>]`。
pub(super) const FEATURE: &[&str] = &["name", "summary", "tools"];

/// `[connection]`。
pub(super) const CONNECTION: &[&str] = &["platform", "sessions", "owner"];

/// `[depends]`、`[recommends]`：`workers` 是以前的写法，读进同一份。
pub(super) const LINKS: &[&str] = &["packages", "workers"];

/// `[worker]`。
pub(super) const WORKER: &[&str] = &["program", "args"];

/// `[page]`。
pub(super) const PAGE: &[&str] = &["dir", "server"];

/// `[tray]`（施工 TR-2）：只有名字，打开的总是这个包自己的后台页。
pub(super) const TRAY: &[&str] = &["name"];

/// `[mascot]`。
pub(super) const MASCOT: &[&str] = &["model"];

/// `[theme]`：`tui`、`web` 两张子表（施工 TH-1）。
pub(super) const THEME: &[&str] = &["tui", "web"];

/// `[theme.tui]`：终端主题。
pub(super) const THEME_TUI: &[&str] = &["file"];

/// `[theme.web]`：网页主题。
pub(super) const THEME_WEB: &[&str] = &["dir"];

/// `[web]`：包带的网页部分（施工 WB-2）。
pub(super) const WEB: &[&str] = &["dir"];

/// `[status_words]`：词包（施工 RW-1），每一档都加的几种语言和只加到一档的 `tiers`。
pub(super) const STATUS_WORDS: &[&str] = &["zh", "en", "ja", "tiers"];

/// `[[status_words.tiers]]`：一档。
pub(super) const STATUS_TIER: &[&str] = &["after", "zh", "en", "ja"];

/// 一个 MCP 服务除了名字的几格：清单的 `[[mcp]]`、系统配置里的服务都是这几格。
pub(super) const MCP_SERVER: [&str; 9] = [
    "command",
    "env",
    "url",
    "bearer",
    "headers",
    "venues",
    "timeout_ms",
    "clicall",
    "idle_seconds",
];

/// `[[mcp]]`：名字加 [`MCP_SERVER`]。
pub(super) const MCP: [&str; 10] = [
    "name",
    MCP_SERVER[0],
    MCP_SERVER[1],
    MCP_SERVER[2],
    MCP_SERVER[3],
    MCP_SERVER[4],
    MCP_SERVER[5],
    MCP_SERVER[6],
    MCP_SERVER[7],
    MCP_SERVER[8],
];

/// `[[slash]]`。
pub(super) const SLASH: &[&str] = &["name", "summary", "argument", "access"];

/// `[[side]]`（施工 Q-3）。
pub(super) const SIDE: &[&str] = &["id", "tier", "name", "summary"];

/// `[[purpose]]`（施工 UP-3）。
pub(super) const PURPOSE: &[&str] = &["id", "name"];

/// `[[search]]`。
pub(super) const SEARCH: &[&str] = &["id", "name"];
/// `[[driver]]`（施工 MD-1，设计 66 第四节）。
pub(super) const DRIVER: &[&str] = &[
    "name",
    "cache",
    "key",
    "base_url",
    "images",
    "files",
    "hosted",
    // 施工 TO-2 起不再起作用，清单里写了照收（`driver.rs`）。
    "quiet_secs",
];

/// `[providers.<编号>]`（施工 PV-4）：同配置里 `[providers.<编号>]` 的几格，`key` 不收（人的 key 在人那一层配）。
pub(super) const PROVIDER: &[&str] = &[
    "name",
    "driver",
    "base_url",
    "catalog",
    "price_multiplier",
    "local",
    "cache",
    "models",
];

/// `[provider_key]`（施工 PK-1）。
pub(super) const PROVIDER_KEY: &[&str] = &["catalog"];

/// `[[widget]]`。
pub(super) const WIDGET: &[&str] = &["id", "place", "title", "scope", "command", "state"];

/// `[guard]`（施工 HK-1）。
pub(super) const GUARD: &[&str] = &["tools", "access", "timeout_ms"];

/// `[after]`（施工 HK-2）。
pub(super) const AFTER: &[&str] = &["tools", "access"];

/// `[export]`。
pub(super) const EXPORT: &[&str] = &["methods", "provides", "plugs"];

/// `[content.<包的编号>]`。
pub(super) const CONTENT: &[&str] = &["dir"];

/// 清单认得的表，照这个先后；哪种包能写哪几张见 `kinds::tables`。
pub(super) const TABLES: [Table; 31] = [
    table("package", &[PACKAGE]),
    Table {
        name: "builtin",
        keys: &[],
        for_authors: false,
    },
    table("command", &[COMMAND]),
    table("process", &[PROCESS]),
    Table {
        name: "ui",
        keys: &[UI],
        for_authors: false,
    },
    table("check", &[CHECK]),
    table(
        "settings",
        &[
            SETTING,
            SETTING_INT,
            SETTING_NUMBER,
            SETTING_OPTION,
            SETTING_TEXT,
            SETTING_EFFORT,
            SETTING_LIST,
            SETTING_RECORD,
            SETTING_GROUP,
            SETTING_REF,
        ],
    ),
    table("features", &[FEATURE]),
    table("connection", &[CONNECTION]),
    table("depends", &[LINKS]),
    table("recommends", &[LINKS]),
    Table {
        name: "worker",
        keys: &[WORKER],
        for_authors: false,
    },
    table("page", &[PAGE]),
    table("tray", &[TRAY]),
    table("mascot", &[MASCOT]),
    table("theme", &[THEME, THEME_TUI, THEME_WEB]),
    table("web", &[WEB]),
    table("status_words", &[STATUS_WORDS, STATUS_TIER]),
    table("mcp", &[&MCP]),
    table("slash", &[SLASH]),
    table("side", &[SIDE]),
    table("purpose", &[PURPOSE]),
    table("search", &[SEARCH]),
    table("driver", &[DRIVER]),
    table("provider_key", &[PROVIDER_KEY]),
    table("providers", &[PROVIDER]),
    table("widget", &[WIDGET]),
    table("guard", &[GUARD]),
    table("after", &[AFTER]),
    table("export", &[EXPORT]),
    table("content", &[CONTENT]),
];

/// 给作者用的一张表。
const fn table(name: &'static str, keys: &'static [&'static [&'static str]]) -> Table {
    Table {
        name,
        keys,
        for_authors: true,
    }
}

/// 认不认得表 `name`。
pub(super) fn known_table(name: &str) -> bool {
    TABLES.iter().any(|table| table.name == name)
}

#[cfg(test)]
mod tests;
