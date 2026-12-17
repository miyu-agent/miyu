//! 读一份配置的字（`internal/blueprint/config.md`「怎么走」第二条第 3 条，施工 8-2）：用 `toml_edit` 解析，照清单一项项认，
//! 记下每一项在第几行；类型、层不对的那一项报问题、不收，别的照收（G8：只丢写错的那一项）。
//!
//! - TOML 写法不对：整份的问题 `syntax`，行、列照 `toml_edit` 报的位置，为什么只取它的原话，不带它印出来的那一行
//!   原文（原文可能很长，密钥文件里更不能印）。
//! - 不在清单里的键：`unknown_key`，警告，原样留在文件里，不进最终值；拼错的给出离得最近的键名。不认识的一张表往里走、一项
//!   一条；值写成行内表的（`key = { secret = … }`）是一个值，报这个键一次、不往里钻（施工 AUD-6）。以前登记过、后来拆掉的键
//!   （`loading.tools.<name>` 这些）也是不认识的键，照样报（施工 AUD-2：还没发版，不留「退役的键不报」那张表）。
//! - 一组键（`ui`）下面写成了一个值：`wrong_type`，期望一张表。
//! - 这一层不能写的：`wrong_layer`；值写得对的照样记下来（不算），`miyu config explain` 列得出它。
//! - 键里人起的名字那一段（施工 8-6）：照清单里的样子认（[`crate::key`]），写法不对的那一段报一条 `bad_format`，底下的
//!   都不收。真的键照 [`crate::key::join`] 的写法记。
//! - 配置里的 `[mcp.<名字>]`（施工 F-9 上）不在清单里，跳过、不报：它由 [`crate::package::configured_mcp`] 读。
//!
//! 开头的 UTF-8 BOM 去掉再解析（读文件的一方已经去掉了，这里再去一次不碍事），行、列照去掉以后的字算。

use std::collections::BTreeMap;
use std::ops::Range;

use toml_edit::{Document, Item as Node, Key, Value as TomlValue};

use crate::item::{Item, Kind, Layer, Record};
use crate::key::{self, Fit};
use crate::problem::{At, Code, Problem, nearest};
use crate::value::{Number, Value};

/// 开头的 UTF-8 BOM。
const BOM: char = '\u{FEFF}';

/// 系统配置里 MCP 服务的那一张表：不在清单里，另读（施工 F-9 上）。
const MCP: &str = "mcp";

/// 读好的一份：写对了的项，和发现的问题。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    /// 写对了的项：真的键到它写的值和位置。不能写在这一层的也在，`counts` 是 `false`。
    pub entries: BTreeMap<String, Entry>,
    /// 一项一项的问题，照在文件里的先后。
    pub problems: Vec<Problem>,
}

/// 一项写的值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// 清单里的哪一项（它的键，可能是带占位的样子，施工 8-6）。
    pub item: &'static str,
    /// 写的值，过了类型的校验。
    pub value: Value,
    /// 键所在的那一行（来源的 `line`）。
    pub line: usize,
    /// 值在哪：这一项的问题（例如收紧）指到它。
    pub at: At,
    /// 值的原文。
    pub raw: String,
    /// 算不算：这一层能写的算；不能写的（`wrong_layer`）不算，只记着给人看。
    pub counts: bool,
}

/// 把字 `text` 当成 `layer` 那一层的文件读，照清单 `items` 认。
///
/// # Errors
///
/// TOML 写法不对：交回那一条 `syntax`，这份文件整份不用（装箱：一条问题的格不少，别让结果跟着变大）。
pub fn parse(items: &[Item], layer: Layer, text: &str) -> Result<Parsed, Box<Problem>> {
    let text = text.strip_prefix(BOM).unwrap_or(text);
    let document = Document::parse(text).map_err(|error| {
        let at = error.span().map(|span| At::of(text, span.start));
        Box::new(Problem {
            at,
            ..Problem::file(Code::Syntax, layer, Some(why(error.message())))
        })
    })?;
    let mut reader = Reader {
        items,
        layer,
        text,
        parsed: Parsed::default(),
    };
    if let Some(root) = document.as_item().as_table_like() {
        reader.table(root, &[], None);
    }
    reader
        .parsed
        .problems
        .sort_by_key(|problem| problem.at.map(|at| (at.line, at.column)));
    Ok(reader.parsed)
}

/// `toml_edit` 的原话只取最后一行（为什么），不带它印出来的原文。群聊内核的场所规则也用它（施工 O-12）。
pub fn why(message: &str) -> String {
    message
        .trim_end()
        .lines()
        .next_back()
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// 这一格的值是一张行内表（`key = { … }`）：写在一行里的一个值，不是表头、点号连着写出来的那种表。
fn inline(node: &Node) -> bool {
    node.as_value().is_some_and(TomlValue::is_inline_table)
}

/// 读的时候手里的几样。
struct Reader<'a> {
    items: &'a [Item],
    layer: Layer,
    text: &'a str,
    parsed: Parsed,
}

impl Reader<'_> {
    /// 一张表 `table`（键的前几段是 `prefix`，最上面的是空的）里的每一格。点号连着写的键（`ui.language = …`）里的表，
    /// 位置照整个键的开头 `anchor` 算：报错指到这一行的键的第一个字。
    fn table(&mut self, table: &dyn toml_edit::TableLike, prefix: &[String], anchor: Option<At>) {
        for (name, _) in table.iter() {
            let Some((key, node)) = table.get_key_value(name) else {
                continue;
            };
            let path: Vec<String> = prefix
                .iter()
                .cloned()
                .chain(std::iter::once(name.to_string()))
                .collect();
            let key_at = anchor.unwrap_or_else(|| self.at(key.span()));
            self.node(&path, key, key_at, node);
        }
    }

    /// 一格：清单里的一项、一组键，或者不认识的。键是一段段的 `path`，在 `key_at`。
    fn node(&mut self, path: &[String], key: &Key, key_at: At, node: &Node) {
        if self.layer == Layer::System && path == [MCP] {
            return;
        }
        let inner = |table: &dyn toml_edit::TableLike| table.is_dotted().then_some(key_at);
        let full = key::join(path);
        let last = path.len() - 1;
        let mut bad = None;
        let mut group = false;
        let mut found = None;
        // 占位不会是最后一段（`list::check`）：名字写错的那一段总在一组键上，在对一组的开头时查出来。
        for item in self.items {
            if matches!(key::fit(item.key, path), Fit::Yes(_)) {
                found = Some(item);
            }
            match key::fit_start(item.key, path) {
                Fit::Yes(_) => group = true,
                Fit::BadName { at, placeholder } if at == last => bad = Some(placeholder),
                _ => {}
            }
        }
        if let Some(item) = found {
            self.item(item, &full, key_at, node);
        } else if group {
            match node.as_table_like() {
                Some(table) => self.table(table, path, inner(table)),
                None => {
                    let at = self.value_at(node, key_at);
                    let raw = self.raw(node, key);
                    // 一组键写成一个值也没有类型，值可能就是密钥：不抄原文（施工 SEC-1）。
                    let problem = Problem::untyped(Code::WrongType, self.layer, &full, at, &raw);
                    self.parsed.problems.push(problem);
                }
            }
        } else if let Some(placeholder) = bad {
            // 人起的名字写法不对：报这一段，底下的都不收（施工 8-6）。
            let mut problem = Problem::item(Code::BadSegment, self.layer, &full, key_at, "");
            problem.got = None;
            problem.name = Some(path[last].clone());
            problem.why = Some(placeholder.to_string());
            self.parsed.problems.push(problem);
        } else if let Some(table) = node.as_table_like().filter(|_| !inline(node)) {
            // 不认识的一张表：往里走，每一项照整个键报，离得最近的键名才找得准（`uii.language` 找得到 `ui.language`）。
            // 行内表不算（施工 AUD-6）：它是写在一行里的一个值（引用密钥、环境变量就这样写），落到下面当一个值报这个键一次。
            self.table(table, path, inner(table));
        } else {
            let raw = self.raw(node, key);
            // 不认识的键没有类型，可能就是拼错的密钥项：不抄原文（施工 SEC-1）。
            let mut problem = Problem::untyped(Code::UnknownKey, self.layer, &full, key_at, &raw);
            problem.suggest = nearest(self.items.iter().map(|item| item.key), &full);
            self.parsed.problems.push(problem);
        }
    }

    /// 清单里的一项 `item`，真的键是 `full`，在 `key_at`。
    fn item(&mut self, item: &Item, full: &str, key_at: At, node: &Node) {
        if let Kind::List(Kind::Record(record)) = item.kind {
            self.records(item, record, full, key_at, node);
            return;
        }
        let at = self.value_at(node, key_at);
        let raw = self.slice(node.span()).unwrap_or_default().to_string();
        let value = node_value(item.kind, node);
        let counts = item.layers.contains(&self.layer);
        // 带密钥的一格不抄原文（施工 SEC-1）：照这一项的类型记。
        let layer = self.layer;
        let problem = |code| Problem::typed(code, layer, full, at, &raw, item.kind);
        if !counts {
            self.parsed.problems.push(problem(Code::WrongLayer));
        }
        let checked = value.ok_or(Code::WrongType).and_then(|value| {
            let warned = crate::driver_ref::check(item, &value)?;
            Ok((value, warned))
        });
        match checked {
            Ok((value, warned)) => {
                // 扩展驱动这时不在选项里的（施工 MD-1，`driver_ref.rs`）：值照留，另记一条警告。
                if let (Some(code), Value::Text(name)) = (warned, &value) {
                    let mut warning = problem(code);
                    warning.name = Some(name.to_string());
                    self.parsed.problems.push(warning);
                }
                let entry = Entry {
                    item: item.key,
                    value,
                    line: key_at.line,
                    at,
                    raw,
                    counts,
                };
                self.parsed.entries.insert(full.to_string(), entry);
            }
            Err(_) if !counts => {}
            Err(code) => self.parsed.problems.push(problem(code)),
        }
    }

    /// 一组字段的列表（施工 PC-2，设计 53 第二节）：写成表的数组 `[[<键>]]`，或者行内的 `[{ … }, …]`。每一项照字段查，问题报到
    /// 「第几项的哪个字段」（`<键>[2].key`，从 0 数）；超过 [`crate::RECORDS_MOST`] 项的整条报 `out_of_range`。有一处不对的
    /// 整条不收（G8 丢的是这一项）。
    fn records(&mut self, item: &Item, record: &Record, full: &str, key_at: At, node: &Node) {
        let raw = self.slice(node.span()).unwrap_or_default().to_string();
        let counts = item.layers.contains(&self.layer);
        let at = self.value_at(node, key_at);
        let layer = self.layer;
        let whole = |code| Problem::typed(code, layer, full, at, &raw, item.kind);
        if !counts {
            self.parsed.problems.push(whole(Code::WrongLayer));
        }
        // 每一项和它在哪：表的数组照表头，行内的照那张行内表。
        let tables: Option<Vec<(&dyn toml_edit::TableLike, At)>> = match node {
            Node::ArrayOfTables(array) => Some(
                array
                    .iter()
                    .map(|table| (table as &dyn toml_edit::TableLike, self.at(table.span())))
                    .collect(),
            ),
            Node::Value(TomlValue::Array(array)) => array
                .iter()
                .map(|value| {
                    value
                        .as_inline_table()
                        .map(|table| (table as &dyn toml_edit::TableLike, self.at(value.span())))
                })
                .collect(),
            _ => None,
        };
        let mut problems = Vec::new();
        let mut values = Vec::new();
        match tables {
            None => problems.push(whole(Code::WrongType)),
            Some(tables) if tables.len() > crate::RECORDS_MOST => {
                problems.push(whole(Code::OutOfRange));
            }
            Some(tables) => {
                for (n, (table, table_at)) in tables.into_iter().enumerate() {
                    let mut fields = BTreeMap::new();
                    for (name, field_node) in table.iter() {
                        let path = format!("{full}[{n}].{name}");
                        let field_at = self.value_at(field_node, table_at);
                        let field_raw = self
                            .slice(field_node.span())
                            .unwrap_or_default()
                            .to_string();
                        let Some(field) = record.fields.iter().find(|field| field.key == name)
                        else {
                            problems.push(Problem::untyped(
                                Code::UnknownField,
                                self.layer,
                                &path,
                                field_at,
                                &field_raw,
                            ));
                            continue;
                        };
                        let checked = node_value(field.kind, field_node)
                            .ok_or(Code::WrongType)
                            .and_then(|value| {
                                field.kind.check(&value)?;
                                Ok(value)
                            });
                        match checked {
                            Ok(value) => {
                                fields.insert(name.to_string(), value);
                            }
                            Err(code) => problems.push(Problem::typed(
                                code, self.layer, &path, field_at, &field_raw, field.kind,
                            )),
                        }
                    }
                    for field in record.fields {
                        if field.default.is_none() && table.get(field.key).is_none() {
                            let path = format!("{full}[{n}].{}", field.key);
                            problems.push(Problem::item(
                                Code::MissingField,
                                self.layer,
                                &path,
                                table_at,
                                "",
                            ));
                        }
                    }
                    values.push(Value::Record(fields));
                }
            }
        }
        if problems.is_empty() {
            let entry = Entry {
                item: item.key,
                value: Value::List(values.into()),
                line: key_at.line,
                at,
                raw,
                counts,
            };
            self.parsed.entries.insert(full.to_string(), entry);
        } else if counts {
            self.parsed.problems.extend(problems);
        }
    }

    /// 一格的值在哪；没有位置的（表头这类）照键的位置。
    fn value_at(&self, node: &Node, key_at: At) -> At {
        match node {
            Node::Value(value) => value
                .span()
                .map_or(key_at, |span| At::of(self.text, span.start)),
            _ => key_at,
        }
    }

    /// 一格的原文：值照它的位置取；表这类取不到的，写成键。
    fn raw(&self, node: &Node, key: &Key) -> String {
        match node {
            Node::Value(value) => self.slice(value.span()).unwrap_or_default().to_string(),
            _ => self
                .slice(key.span())
                .unwrap_or_else(|| key.get())
                .to_string(),
        }
    }

    /// 照位置取原文。
    fn slice(&self, span: Option<Range<usize>>) -> Option<&str> {
        span.and_then(|span| self.text.get(span))
    }

    /// 照位置算行列；没有位置的当第一行第一列。
    fn at(&self, span: Option<Range<usize>>) -> At {
        span.map_or(At { line: 1, column: 1 }, |span| {
            At::of(self.text, span.start)
        })
    }
}

/// 照类型读一格（一个值，或者有表头的密钥）：密钥照引用读；网址先试引用（`{ env = … }`，施工 8-6b；`{ secret = … }` 也读得出
/// 字节，交给 `Kind::check` 去挡），不是引用形状的再照字读；别的照 [`read`]。读不成的是空的。
fn node_value(kind: Kind, node: &Node) -> Option<Value> {
    match kind {
        Kind::Secret => crate::secret::read_node(node).map(Value::Secret),
        Kind::Url => crate::secret::read_node(node)
            .map(Value::Secret)
            .or_else(|| node.as_value().and_then(|value| read(kind, value))),
        kind => node.as_value().and_then(|value| read(kind, value)),
    }
}

/// 照类型读一个 TOML 的值：选项、网址、名字、引用、文字、时长要字，开关要布尔，整数要整数，小数要小数或整数，密钥要只有一格的行内表，列表要数组、
/// 每一个照元素的类型。别的写法读不成。有表头的密钥不是值，不走这里（`secret::read_node`）。
///
/// 只认 TOML 的形状，不查值合不合类型：读出来的还要过 [`Kind::check`]（范围、选项、写法）。读不成的是空的，调用的一方照
/// `wrong_type` 报。公开给别的 crate 读自己的 TOML 时照配置清单的类型认（施工 O-1：群聊内核的场所规则，
/// `internal/blueprint/chat.md`「在哪」）。
pub fn read(kind: Kind, value: &TomlValue) -> Option<Value> {
    match (kind, value) {
        (
            Kind::Option(_)
            | Kind::Url
            | Kind::Name
            | Kind::Persona
            | Kind::Knowledge
            | Kind::Preset
            | Kind::Effort { .. }
            | Kind::Reference
            | Kind::Model
            | Kind::ModelOr(_)
            | Kind::Text { .. }
            | Kind::Lines { .. }
            | Kind::English { .. }
            | Kind::Duration { .. },
            TomlValue::String(text),
        ) => Some(Value::Text(std::borrow::Cow::Owned(text.value().clone()))),
        // 小数也收整数：`price_multiplier = 1` 是常见的写法（施工 8-7）。
        (Kind::Float { .. }, TomlValue::Float(number)) => {
            Some(Value::Float(Number::new(*number.value())))
        }
        (Kind::Float { .. }, TomlValue::Integer(number)) => {
            Some(Value::Float(Number::new(*number.value() as f64)))
        }
        (Kind::Bool, TomlValue::Boolean(on)) => Some(Value::Bool(*on.value())),
        (Kind::Int { .. }, TomlValue::Integer(number)) => Some(Value::Int(*number.value())),
        (Kind::Secret, TomlValue::InlineTable(table)) => {
            crate::secret::Reference::read(table).map(Value::Secret)
        }
        // 一组字段（施工 PC-2）：行内表，认得的字段照字段的类型读；不认得的、读不成的整个读不成（逐个报在 `Reader::records`）。
        (Kind::Record(record), TomlValue::InlineTable(table)) => table
            .iter()
            .map(|(name, value)| {
                let field = record.fields.iter().find(|field| field.key == name)?;
                Some((name.to_string(), read(field.kind, value)?))
            })
            .collect::<Option<BTreeMap<_, _>>>()
            .map(Value::Record),
        (Kind::List(inner), TomlValue::Array(array)) => array
            .iter()
            .map(|value| read(*inner, value))
            .collect::<Option<Vec<_>>>()
            .map(|values| Value::List(values.into())),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
