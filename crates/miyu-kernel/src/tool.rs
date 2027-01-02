//! 内核眼里的工具（`internal/designs/05-内核接口.md` 第六节）：访问类别、参数格式；执行之前的
//! 参数修正；内核替工具写给模型的几句见 [`ToolTexts`]。
//!
//! 工具由软件包提供，内核不内置（`10-自带软件.md` 第一节）。内核只要知道两样：能不能和别的
//! 一起跑（看访问类别），参数长什么样（修正畸形参数）。

pub mod shape;

/// 按意图查找可见工具的入口（设计 25 W13）。
pub const PLUGIN_SEARCH: &str = "plugin_search";
/// 按需查询工具格式的入口（设计 25 W11）。
pub const PLUGIN_DESCRIBE: &str = "plugin_describe";
/// 单次查询最多给出八件工具的参数，限制一次追加进历史的格式数量（施工 LL-3）。
pub const PLUGIN_BATCH: usize = 8;
/// 用已知参数调用目录中工具的入口（设计 25 W11）。
pub const PLUGIN_INVOKE: &str = "plugin_invoke";
/// 查询当前会话可见技能的固定入口（设计 25 W12）。
pub const SKILL_SEARCH: &str = "skill_search";
/// 一次查询返回的条数上限，组目录时也用它估算一次查询的代价。
pub const SKILL_RESULTS: usize = 5;

/// 目录和压缩清单里可以直接写入括号的短字段名（施工 LL-6）。
/// 只约束提示，工具真正接受的字段仍由各自的参数格式决定。
#[must_use]
pub fn brief_argument(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 32
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// 能交给模型的一条技能摘要（施工 LL-2）。没有技能正文和权限。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SkillSummary {
    /// 技能的名字。
    pub name: String,
    /// 技能头部的说明。
    pub description: String,
    /// 正文文件的位置，读它仍需经过读文件工具。
    pub path: String,
}

mod subject;
mod texts;

use serde_json::{Map, Value};

use crate::raw::RawJson;
use crate::text_enum::text_enum;

pub use subject::Subject;
pub use texts::{ToolTextSources, ToolTexts, Worded};

text_enum!(
    /// 工具的访问类别。权限策略、能不能一起跑、撤销前要不要存档，都看它。请人确认时，请求也
    /// 写明要的是哪一类（`03-事件模型.md` 第三节「确认的事件怎么写」）。
    Access {
        /// 只读：可以和别的只读调用一起跑。
        Read = "read",
        /// 写文件。
        Write = "write",
        /// 执行命令。
        Execute = "execute",
        /// 访问网络。
        Network = "network",
        /// 对外发消息。
        Outbound = "outbound",
        /// 在通讯平台的场所里做的事（施工 O-31 前，`kernel/tools.md`）：撤回、禁言、戳一戳这些。只在场所会话里能用，
        /// 权限策略放行、不问人；本机的会话里拒绝，工具的 `venues` 有 `local` 的照 [`Access::Outbound`] 判（施工 O-31 补）。谁能叫、
        /// 能动谁由提供者照 `by`、`owner` 自己挡（`providers.md`）。
        Venue = "venue",
        /// 改这台机器上装了什么（施工 F-10 下，`internal/blueprint/tools/package.md`）：装、卸软件包，打开扩展。算写入；权限策略
        /// 照级别判：完全放开放行，工作区每次问人，只读拒绝。
        Install = "install",
    }
);

impl Access {
    /// 要不要写入：写文件的、改装了什么的（施工 F-10 下），和不认识的，按最严的算。只读时内核拦下的就是这些
    /// （`02-内核.md` 第六节「权限级别怎么切」「确认怎么走」）。在场所里做的事（[`Access::Venue`]）不算：只读管的是这台机器，
    /// 只读开着她照样能在群里回话，同理。
    pub fn writes(&self) -> bool {
        matches!(self, Access::Write | Access::Install | Access::Other(_))
    }

    /// 脚本里能不能调（施工 M-1，设计 `39-脚本调工具.md` 第三节第 1 条）：只读、联网、执行三类；`clicall` 开着也得是这三类。
    /// 内核收嵌套调用时照它拦，给她看的名单（施工 M-4）照它列。
    pub fn scriptable(&self) -> bool {
        matches!(self, Access::Read | Access::Network | Access::Execute)
    }
}

/// 一件工具的职能（施工 XG-2 上，`internal/designs/64-工具职能.md` 第四节）：核心要找「哪件是干这个的」时照它认，不照工具的名字，
/// 第三方的工具声明了同样的职能同样认。内核自己不看它；放在这里是因为工具的规格（`miyu-tool`）和快照的工具面（`miyu-policy`）
/// 两边都要。取值是一张封闭的表：认不得的读不进（自带的说明文件报错、扩展交的拒 `bad_params`），要加职能就加一项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// 读文本文件（参数里给路径）：技能正文靠它读，工具面上有一件这样的才列技能。
    ReadFile,
}

impl Role {
    /// 写在规格、快照里的样子。
    pub fn as_str(self) -> &'static str {
        match self {
            Role::ReadFile => "read_file",
        }
    }
}

/// 一件工具给哪种会话（施工 XG-2 上，`internal/designs/64-工具职能.md` 第五节）：组工具面（`miyu-session` 的 `face()`）时照它多拿掉，
/// 不让一件工具出现在它本来出现不了的会话里。取值是封闭的，写在说明文件里认不得的读不进。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// 哪种会话都给。
    #[default]
    Any,
    /// 本机的会话，场所里的不给。
    Local,
    /// 本机的主会话，场所的、子会话不给。
    LocalMain,
    /// 本机的主会话，而且有人看着（能回答问题）。
    LocalMainAttended,
    /// 派子会话的工具：本机的、造的时候关掉了沙盒的场所会话（施工 VL-4），子代理的层数没到上限。
    Spawn,
    /// 会话树里的会话（施工 VL-4）：本机的，和造的时候关掉了沙盒的场所会话（能派、能当子代理的那几种）。父子之间留言的工具。
    Tree,
}

/// 内核要知道的一件工具：访问类别、参数格式、脚本里能不能调。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRule {
    /// 访问类别。
    pub access: Access,
    /// 参数的 JSON Schema，和工具面上的一样。
    pub parameters: RawJson,
    /// 脚本里能调（施工 M-2，`39-脚本调工具.md` 第三节）：嵌套调用在访问类别之外再查它，不是 `true` 的当场拒。
    pub clicall: bool,
    /// 不上工具面（施工 BS-1 中，`miyu_tool::Tool::command_only`）：她直接调的当不认识，`miyu call` 调的也当不认识；只有核心自带的命令
    /// 经通道调（嵌套调用的 [`crate::session::NestedInput::Call`] 带 `command`）才认，访问类别那道硬规矩、`clicall` 都不查。
    pub command_only: bool,
}

/// 参数不是一个 JSON 对象，修正不了。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAnObject;

/// 照参数格式修正模型给的参数原文，返回交给执行的参数：一个 JSON 对象的原文。
///
/// 只动参数格式里声明了类型的参数：被写成字符串的数组、对象、整数、数字、布尔，
/// 能还原成那个类型才换；声明成字符串的，一个字节都不碰。顺着 `properties`、`items` 往下走，
/// 嵌套的也修（施工 4-9 再补二）。什么都没改的，原文照交。
/// 什么都没写的，当成空对象：有的供应商给没有参数的调用发空字符串。
///
/// # Errors
///
/// 参数不是一个 JSON 对象，返回 [`NotAnObject`]。
pub fn repair(parameters: &RawJson, args: &str) -> Result<String, NotAnObject> {
    if args.trim().is_empty() {
        return Ok("{}".to_string());
    }
    let mut object: Map<String, Value> = serde_json::from_str(args).map_err(|_| NotAnObject)?;
    let schema: Value = match serde_json::from_str(parameters.get()) {
        Ok(schema) => schema,
        Err(_) => return Ok(args.to_string()),
    };
    if fix_object(&mut object, &schema) {
        Ok(Value::Object(object).to_string())
    } else {
        Ok(args.to_string())
    }
}

/// 照 `schema` 的 `properties` 修一个对象的各格。换过一格就交回真。
fn fix_object(object: &mut Map<String, Value>, schema: &Value) -> bool {
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return false;
    };
    let mut repaired = false;
    for (name, declared) in properties {
        if let Some(value) = object.get_mut(name) {
            repaired |= fix(value, declared);
        }
    }
    repaired
}

/// 照声明 `declared` 修一格：写成字符串的还原成声明的类型；还原出来的、本来就是的对象和数组，照声明接着往下修
/// （对象看 `properties`，数组的每一项看 `items`）。换过就交回真。
fn fix(value: &mut Value, declared: &Value) -> bool {
    let Some(kind) = declared.get("type").and_then(Value::as_str) else {
        return false;
    };
    let mut repaired = false;
    if let Value::String(text) = value {
        let Some(restored) = restore(kind, text.trim()) else {
            return false;
        };
        *value = restored;
        repaired = true;
    }
    let inner = match value {
        Value::Object(object) if kind == "object" => fix_object(object, declared),
        Value::Array(items) if kind == "array" => declared.get("items").is_some_and(|each| {
            items
                .iter_mut()
                .fold(false, |any, item| fix(item, each) | any)
        }),
        _ => false,
    };
    repaired | inner
}

/// 一段字能不能还原成声明的类型。布尔大小写都收：模型发过 Python 风格的 `"False"`。
fn restore(kind: &str, text: &str) -> Option<Value> {
    match kind {
        "array" if text.starts_with('[') => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_array),
        "object" if text.starts_with('{') => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object),
        "integer" => text.parse::<i64>().ok().map(Value::from),
        "number" => text
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .map(Value::from),
        "boolean" => match text.to_ascii_lowercase().as_str() {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests;
