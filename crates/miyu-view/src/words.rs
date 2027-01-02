//! 给人看的字由外面交进来（这里不读文件）：工具的显示名和对象、说法换成字。端点照资源目录的 `human/<语言>.json`
//! 交一份连接的语言的、一份英文的；工具算哪一类照 `core/view.json`。

use std::collections::BTreeMap;

use serde::Deserialize;

use miyu_kernel::event::Said;
use miyu_kernel::tool::Subject;

/// 一种语言的字。
pub trait Words {
    /// 工具 `name` 的显示名，和它的对象取哪一个参数；没有的是 `None`。
    fn face(&self, name: &str) -> Option<Face>;

    /// 编号是 `key` 的说法换成字，字段照 `fields` 换；没有这一句的是 `None`。
    fn say(&self, said: &Said) -> Option<String>;
}

/// 一件工具给人看的样子。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// 显示名。
    pub name: String,
    /// 对象取哪个参数：一个，或者照先后的几个、取第一个有值的（施工 PK-H1）。
    pub subject: Option<Subject>,
}

/// 工具算哪一类：收起那一行照它数，标题照它写。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// 执行命令。
    Command,
    /// 编辑、写入。
    Edit,
    /// 派子代理。
    Agent,
    /// 留言。
    Message,
    /// 记住一条（项目主人 2026-10-17 定：收起那一行单算）。
    Remember,
    /// 网络搜索（项目主人 2026-10-19 定：收起那一行单算）。
    Search,
    /// 抓网页（同上）。
    Fetch,
}

/// `core/view.json`：语言之外的那几样。
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinds {
    /// 工具名到它算哪一类；不在里面的算别的工具。
    #[serde(default)]
    pub kinds: BTreeMap<String, ToolKind>,
    /// 参数里哪一格是别的会话的编号。
    #[serde(default)]
    pub session_arg: Option<String>,
    /// 供应商侧工具（施工 HT-3，设计 `71-供应商侧工具.md` 第三节第 4 条）：供应商自己的工具名对到核心的哪件工具。不在里面的
    /// 写原名、没有对象、算别的工具。
    #[serde(default)]
    pub hosted: BTreeMap<String, Hosted>,
}

/// 一件供应商侧工具照核心的哪件画（`core/view.json` 的 `hosted` 表的一项）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hosted {
    /// 核心的工具名：显示名、种类（搜索、读网页）照它。
    #[serde(rename = "as")]
    pub core: String,
    /// 对象看供应商那件工具的哪个参数（各家参数名不一样）；拿不准的不写，没有对象。
    #[serde(default)]
    pub subject: Option<String>,
}

impl Kinds {
    /// 工具 `name` 算哪一类。
    #[must_use]
    pub fn of(&self, name: &str) -> Option<ToolKind> {
        self.kinds.get(name).copied()
    }

    /// 供应商侧工具 `name` 对到的核心那件工具；对不上的是 `None`。
    #[must_use]
    pub fn hosted_as(&self, name: &str) -> Option<&Hosted> {
        self.hosted.get(name)
    }
}

/// 投影要的全部字：连接的语言一份，英文一份（收起那一行另给英文），工具的分类，家目录。
pub struct Texts {
    /// 连接的语言。
    pub local: Box<dyn Words + Send + Sync>,
    /// 英文。
    pub english: Box<dyn Words + Send + Sync>,
    /// 工具的分类。
    pub kinds: Kinds,
    /// 核心这台机器的家目录：对象里的路径在它底下的写成 `~/…`。
    pub home: Option<String>,
    /// 技能的名字到给人看的名字（施工 9-8 四补）：照连接的语言挑好的；没有的照技能的名字。读技能那一刻记下了显示名的
    /// 照记下的（施工 9-8 五补），这一份只给以前的日志兜底。
    pub skills: BTreeMap<String, String>,
    /// 工具目录里这一刻的工具给人看的名字（施工 9-8 六补）：脚本、MCP 的、扩展的工具交的，照连接的语言挑好的；核心自带的
    /// 照核心的字，不在里面。结果里记下了的照记下的，这一份给还在跑的、以前的日志兜底。
    pub tools: BTreeMap<String, String>,
    /// 工具目录里这一刻的工具标题后面跟哪个参数（施工 9-8 十一补）：脚本、MCP 的、扩展的工具自己说的 `subject`；核心自带的
    /// 照核心的字，不在里面。
    pub subjects: BTreeMap<String, Subject>,
    /// 工具目录里这一刻每件工具属于哪个包（施工 X-24）：收起那一行判「只为发一张图」用。
    pub packages: BTreeMap<String, String>,
    /// 连接的语言（施工 9-8 五补）：从记下的显示名里挑一种。
    pub language: String,
    /// 供应商编号到给人看的名字（施工 HT-3）：供应商侧工具的标题 `via` 照它写，不在里面的写编号。
    pub providers: BTreeMap<String, String>,
}

/// 照语言 `language` 从一张显示名表里挑一个（施工 9-8 五补）：这种语言没写的照 `en`、`zh`、`ja` 的先后，都没写的没有。和
/// 端点挑技能、包的名字一个规矩。
pub(crate) fn pick(names: &BTreeMap<String, String>, language: &str) -> Option<String> {
    [language, "en", "zh", "ja"]
        .iter()
        .find_map(|language| names.get(*language).cloned())
}

/// 说法的编号，都在内核那一份的 `view/` 下面。
pub(crate) mod keys {
    pub const PREPARE: &str = "core/view/prepare";
    pub const TOOL_DESCRIBE: &str = "core/view/tool-describe";
    pub const ON_SESSION: &str = "core/view/on-session";
    pub const PARENT: &str = "core/view/parent";
    pub const THOUGHT_FOR: &str = "core/view/summary/thought-for";
    pub const REASON_WITH: &str = "core/view/error/with";
    pub const CLASS: &str = "core/view/error/class";
    pub const STATUS: &str = "core/view/error/status";
    pub const SUMMARY: &str = "core/view/summary";
}

/// 照编号和字段说一句。
pub(crate) fn say(words: &dyn Words, key: &str, fields: &[(&str, String)]) -> Option<String> {
    let mut said = Said::new(key);
    for (name, value) in fields {
        said.fields.insert((*name).to_string(), value.clone());
    }
    words.say(&said)
}

/// 数是 `count` 的一句：是 1 的编号多接 `/one`（`human.rs`「一个的时候说单数」）。
pub(crate) fn count(words: &dyn Words, key: &str, count: usize) -> String {
    let key = match count {
        1 => format!("{key}/one"),
        _ => key.to_string(),
    };
    say(words, &key, &[("count", count.to_string())]).unwrap_or_else(|| count.to_string())
}
