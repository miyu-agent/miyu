//! 一项的类型（`internal/blueprint/config.md`「类型」）：能写什么、怎么查、环境变量里的怎么读。

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::key::{self, ID, MODEL};
use crate::problem::Code;
use crate::secret::Reference;
use crate::value::Value;

/// 一项的类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 选项：只能是列出的几个之一，区分大小写，至少两个。写成字。
    Option(&'static [&'static str]),
    /// 开关：`true`、`false`（施工 8-2）。
    Bool,
    /// 密钥：`{ secret = "<名字>" }` 或 `{ env = "<变量>" }`，只写引用、不写密钥本身（施工 8-5，第九条第 5 条）。
    Secret,
    /// 整数：在 `min` 到 `max` 之间，两头都算（施工 8-6：模型的窗口）。
    Int {
        /// 最小。
        min: i64,
        /// 最大。
        max: i64,
    },
    /// 网址：`http://`、`https://` 开头，后面有主机名，没有空白、控制字符（施工 8-6：供应商的地址）。写成字；也能写
    /// `{ env = "<变量>" }`，照核心起来时的环境取（施工 8-6b，没有 `{ secret = … }`：地址不进密钥文件）。
    Url,
    /// 名字：小写字母开头，只有小写字母、数字、`-`、`_`，最长 64 个字符（施工 8-6：目录里供应商的编号）。写成字。
    Name,
    /// 引用：一个模型 `<供应商>/<模型>` 或者一个池 `@<池>`（`models.md`「两种写法」，施工 8-6：`models.chat`）。写成字。
    /// 这里只查写法；指的供应商、池在不在，读进来以后跨项查（[`crate::dangling`]，施工 8-8）。
    Reference,
    /// 模型：只能是 `<供应商>/<模型>`，不能是池（`models.md`「哪里能写哪几种」池的成员那一行，施工 8-8：池的成员是它的列表）。
    /// 写成字。
    Model,
    /// 人格的编号（施工 PC-3，设计 53 第四节，软件包清单的 `type = "persona"`）：写法同 [`Kind::Name`]。有没有这个人格不在这里
    /// 查：`check` 照核心手里的人格另查，没有的报警告 `unknown_persona`（人格可能以后才建，不挡）。写成字。
    Persona,
    /// 知识库的编号（施工 PC-3，`type = "knowledge"`）：同 [`Kind::Persona`]，没有的报警告 `unknown_knowledge`。写成字。
    Knowledge,
    /// 预设的编号（施工 PC-3 补，`type = "preset"`）：同 [`Kind::Persona`]，没有的报警告 `unknown_preset`。写成字。
    Preset,
    /// 思考强度（施工 PC-5，设计 53 第四节，软件包清单的 `type = "effort"`）：一档的名字，照 [`effort_written`] 查（同
    /// `model.call` 的 `effort`）。不照哪个模型的档位查：模型没有的那一档调用时照配置走（施工 MC-2），跟着的模型也会换。写成字。
    Effort {
        /// 它跟着的那个选模型的项的完整键（`<前缀>.<名字>`）：只交 `config.schema`，头照它找那一项现在选的模型；查值不看它。
        model: &'static str,
    },
    /// 列表：每一个照元素的类型（施工 8-6：供应商的几个 key 是密钥的列表）。元素不能再是列表。
    List(&'static Kind),
    /// 几个字之一或者一个模型（施工 R-5 补：`models.embedding` 写 `local`、`off` 或 `<供应商>/<模型>`）：等于列出的字的就是
    /// 那个字（模型的写法一定带 `/`，撞不上）；别的照 [`Kind::Model`] 查写法，不收池。指的供应商在不在，读进来以后跨项查
    /// （[`crate::dangling`]）。写成字。
    ModelOr(&'static [&'static str]),
    /// 小数：在 `min` 到 `max` 之间，两头都算；`nan`、`inf` 不收，整数也收（施工 8-7：倍率、价格）。范围写成整数就够用。
    Float {
        /// 最小。
        min: i64,
        /// 最大。
        max: i64,
    },
    /// 文字：最多 `max` 个字符，不是空的，没有控制字符（施工 8-7：币种、思考强度）。写成字。
    Text {
        /// 最多几个字符。
        max: usize,
    },
    /// 几行字（施工 P-9 三补：更多描述）：同 [`Kind::Text`]，只是能换行（`\n`），别的控制字符照旧不收。写成字；`config.schema`
    /// 的 `type` 照旧是 `text`，设置页照 `control` 画成几行的框。
    Lines {
        /// 最多几个字符（换行也算一个）。
        max: usize,
    },
    /// 给模型看的字：一行英文，最多 `max` 个字符，不是空的，没有控制字符，CJK 的字不到一半（施工 8-8 补：池的说明）。写成字。
    English {
        /// 最多几个字符。
        max: usize,
    },
    /// 一组字段（施工 PC-2，设计 53 第二节）：只用作 [`Kind::List`] 的元素，列表里每一项是一张表，照 [`Record`] 的字段查。写成
    /// 表的数组（`[[<前缀>.accounts]]`），协议上是对象的数组。
    Record(&'static Record),
    /// 时长：正整数，后面可以跟 `s`、`m`、`h`，不写是秒（照 `miyu ask --timeout`，[`duration`]）；在 `min` 到 `max` 秒
    /// 之间，两头都算（施工 8-7：目录多久拉一次）。写成字。
    Duration {
        /// 最短，秒。
        min: u64,
        /// 最长，秒。
        max: u64,
    },
}

/// 列表里一项的几个字段（施工 PC-2）：每个字段是一个配置项的样子，键是字段名，类型、默认值、界面提示照它；`layers`、`applies`
/// 跟着整项，字段里的不看。字段不能再是列表、`Record`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// 字段，照清单写的先后。
    pub fields: &'static [crate::Item],
    /// 拿哪个字段当每一项的标题（`text`、`name`、`option` 之一）；没写的头照「第几项」写。
    pub title: Option<&'static str>,
}

/// 一张 `Record` 列表最多几项（设计 53 第二节第 4 条）。
pub const RECORDS_MOST: usize = 100;

impl Record {
    /// 一项 `fields` 的问题：没写、没有默认值的字段 `missing_field`，不认识的字段 `unknown_field`，写了的照字段的类型查。交回
    /// 字段名和原因码，照字段的先后、不认识的接在后面。
    pub fn problems(&self, fields: &BTreeMap<String, Value>) -> Vec<(String, Code)> {
        let mut found = Vec::new();
        for field in self.fields {
            match fields.get(field.key) {
                None if field.default.is_none() => {
                    found.push((field.key.to_string(), Code::MissingField));
                }
                None => {}
                Some(value) => {
                    if let Err(code) = field.kind.check(value) {
                        found.push((field.key.to_string(), code));
                    }
                }
            }
        }
        for name in fields.keys() {
            if !self.fields.iter().any(|field| field.key == name) {
                found.push((name.clone(), Code::UnknownField));
            }
        }
        found
    }
}

/// 一个值的问题，带着它在值里的位置（施工 PC-2）：`Record` 的列表照「第几项的哪个字段」交（`[2].key`，第几项从 0 数），太多
/// 项的整条交（位置是空的）；别的照 [`Kind::check`]。
pub fn value_problems(kind: Kind, value: &Value) -> Vec<(String, Code)> {
    match (kind, value) {
        (Kind::List(Kind::Record(record)), Value::List(values)) => {
            if values.len() > RECORDS_MOST {
                return vec![(String::new(), Code::OutOfRange)];
            }
            let mut found = Vec::new();
            for (n, value) in values.iter().enumerate() {
                match value {
                    Value::Record(fields) => found.extend(
                        record
                            .problems(fields)
                            .into_iter()
                            .map(|(field, code)| (format!("[{n}].{field}"), code)),
                    ),
                    _ => found.push((format!("[{n}]"), Code::WrongType)),
                }
            }
            found
        }
        _ => kind
            .check(value)
            .err()
            .map(|code| (String::new(), code))
            .into_iter()
            .collect(),
    }
}

impl Kind {
    /// 这个值合不合这种类型。
    pub fn accepts(&self, value: &Value) -> bool {
        self.check(value).is_ok()
    }

    /// 这个值合不合这种类型，不合的说是哪一种不合：写成了别的类型 `wrong_type`，选项不在列出的几个里
    /// `not_an_option`，数不在范围里 `out_of_range`，网址、名字、引用、文字、给模型看的字写法不对 `bad_format`。
    ///
    /// # Errors
    ///
    /// 不合的那一种原因码。
    pub fn check(&self, value: &Value) -> Result<(), Code> {
        match (self, value) {
            (Kind::Option(options), Value::Text(text)) => match options.contains(&text.as_ref()) {
                true => Ok(()),
                false => Err(Code::NotAnOption),
            },
            (Kind::Bool, Value::Bool(_)) | (Kind::Secret, Value::Secret(_)) => Ok(()),
            (Kind::Int { min, max }, Value::Int(number)) => match (*min..=*max).contains(number) {
                true => Ok(()),
                false => Err(Code::OutOfRange),
            },
            (Kind::Url, Value::Text(text)) => ok_or_format(url(text)),
            // 网址也能是环境变量的引用（施工 8-6b）；`{ secret = … }` 不是合法的写法，落到最后的 `wrong_type`。
            (Kind::Url, Value::Secret(Reference::Env(_))) => Ok(()),
            (Kind::Name | Kind::Persona | Kind::Knowledge | Kind::Preset, Value::Text(text)) => {
                ok_or_format(crate::secret::valid_name(text))
            }
            (Kind::Reference, Value::Text(text)) => ok_or_format(reference(text)),
            (Kind::Effort { .. }, Value::Text(text)) => ok_or_format(effort_written(text)),
            (Kind::Model, Value::Text(text)) => ok_or_format(model(text)),
            (Kind::ModelOr(words), Value::Text(text)) => match words.contains(&text.as_ref()) {
                true => Ok(()),
                false => ok_or_format(model(text)),
            },
            (Kind::List(Kind::Record(_)), Value::List(values)) if values.len() > RECORDS_MOST => {
                Err(Code::OutOfRange)
            }
            (Kind::List(inner), Value::List(values)) if !matches!(inner, Kind::List(_)) => {
                values.iter().try_for_each(|value| inner.check(value))
            }
            (Kind::Record(record), Value::Record(fields)) => {
                match record.problems(fields).first() {
                    Some((_, code)) => Err(*code),
                    None => Ok(()),
                }
            }
            (Kind::Float { min, max }, Value::Float(number)) => {
                let number = number.get();
                match number.is_finite() && (*min as f64..=*max as f64).contains(&number) {
                    true => Ok(()),
                    false => Err(Code::OutOfRange),
                }
            }
            (Kind::Text { max }, Value::Text(text)) => ok_or_format(
                !text.is_empty()
                    && text.chars().count() <= *max
                    && !text.chars().any(char::is_control),
            ),
            (Kind::Lines { max }, Value::Text(text)) => ok_or_format(
                !text.trim().is_empty()
                    && text.chars().count() <= *max
                    && !text.chars().any(|c| c.is_control() && c != '\n'),
            ),
            (Kind::English { max }, Value::Text(text)) => {
                ok_or_format(english::english(text, *max))
            }
            (Kind::Duration { min, max }, Value::Text(text)) => match duration(text) {
                Some(length) if (*min..=*max).contains(&length.as_secs()) => Ok(()),
                Some(_) => Err(Code::OutOfRange),
                None => Err(Code::BadFormat),
            },
            _ => Err(Code::WrongType),
        }
    }

    /// 协议上的写法（`config.schema` 的 `type`）：`option`、`bool`、`secret`、`int`、`url`、`name`、`reference`、`model`、
    /// `list`、`model_or`、`float`、`text`、`english`、`duration`、`record`（列表的元素，施工 PC-2）。
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Option(_) => "option",
            Kind::Bool => "bool",
            Kind::Secret => "secret",
            Kind::Int { .. } => "int",
            Kind::Url => "url",
            Kind::Name => "name",
            Kind::Reference => "reference",
            Kind::Model => "model",
            Kind::List(_) => "list",
            Kind::ModelOr(_) => "model_or",
            Kind::Float { .. } => "float",
            Kind::Text { .. } | Kind::Lines { .. } => "text",
            Kind::English { .. } => "english",
            Kind::Duration { .. } => "duration",
            Kind::Record(_) => "record",
            Kind::Persona => "persona",
            Kind::Knowledge => "knowledge",
            Kind::Preset => "preset",
            Kind::Effort { .. } => "effort",
        }
    }

    /// 环境变量里写的值（`config.md` 第二条第 5 条）：去掉前后空白；选项不分大小写，交回清单里的写法（`MIYU_LOG`
    /// 原来就不分，`log.md` 第 3 条）；开关只认 `true`、`false`，不分大小写。读不懂的是空的。别的类型不由环境变量压过：
    /// 要用环境变量里的 key，配置里写 `{ env = … }`。
    pub fn from_env(&self, text: &str) -> Option<Value> {
        let text = text.trim();
        match self {
            Kind::Option(options) => options
                .iter()
                .find(|option| option.eq_ignore_ascii_case(text))
                .map(|option| Value::Text(Cow::Borrowed(option))),
            Kind::Bool => match text.to_ascii_lowercase().as_str() {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => None,
            },
            _ => None,
        }
    }
}

/// 一档思考强度最多几个字符（施工 MC-2）。
pub const EFFORT_MOST: usize = 32;

/// 一档思考强度的名字合不合写法（施工 PC-5）：1 到 [`EFFORT_MOST`] 个字符，没有控制字符；档位名照目录原样，别的字符都收。
/// 包的 `effort` 配置项（[`Kind::Effort`]）和 `model.call` 的 `effort` 共用这一个，两边不会对不上。
pub fn effort_written(text: &str) -> bool {
    (1..=EFFORT_MOST).contains(&text.chars().count()) && !text.chars().any(char::is_control)
}

/// 写法对的是对的，不对的是 `bad_format`。
fn ok_or_format(good: bool) -> Result<(), Code> {
    match good {
        true => Ok(()),
        false => Err(Code::BadFormat),
    }
}

/// 网址的写法：`http://`、`https://` 开头（不分大小写），主机名不是空的，整串没有空白和控制字符。
fn url(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let rest = match lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    {
        Some(rest) => rest,
        None => return false,
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty() && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// 时长的写法（施工 8-7，照 `miyu ask --timeout`，`cli/ask.md`）：非负整数，后面可以跟单位 `s`、`m`、`h`，不写是秒。`0` 读成零
/// （施工 TO-1：`jobs.max_running` 的 `0` 是不限；别的项照范围报超出范围）。负数、小数、别的单位、乘出来溢出的读不成。
pub fn duration(text: &str) -> Option<std::time::Duration> {
    let (number, scale) = match text.as_bytes().last()? {
        b's' => (&text[..text.len() - 1], 1),
        b'm' => (&text[..text.len() - 1], 60),
        b'h' => (&text[..text.len() - 1], 3600),
        _ => (text, 1),
    };
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let seconds = number.parse::<u64>().ok()?.checked_mul(scale)?;
    Some(std::time::Duration::from_secs(seconds))
}

/// 引用的写法（`models.md`「两种写法」）：`@` 加池的名字；或者在第一个 `/` 处切开，前面是供应商的编号，后面是模型名，两边
/// 都不是空的。
fn reference(text: &str) -> bool {
    pointed(text).is_some()
}

/// 模型的写法：在第一个 `/` 处切开，前面是供应商的编号，后面是模型名，两边都不是空的（施工 8-8）。
fn model(text: &str) -> bool {
    matches!(pointed(text), Some(Pointed::Provider(_)))
}

/// 一个引用指的是什么：模型指的是那一家供应商，`@` 开头的是那个池（施工 8-8，[`crate::dangling`] 照它查在不在）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pointed<'a> {
    /// 模型 `<供应商>/<模型>` 的那一家。
    Provider(&'a str),
    /// `@<池>` 的那个池。
    Pool(&'a str),
}

/// 照引用的写法读出指的是什么；写法不对的是空的。
pub(crate) fn pointed(text: &str) -> Option<Pointed<'_>> {
    if let Some(pool) = text.strip_prefix('@') {
        return key::valid(ID, pool).then_some(Pointed::Pool(pool));
    }
    match text.split_once('/') {
        Some((provider, model)) if key::valid_provider(provider) && key::valid(MODEL, model) => {
            Some(Pointed::Provider(provider))
        }
        _ => None,
    }
}

mod english;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod model_or_tests;

#[cfg(test)]
mod effort_tests;
