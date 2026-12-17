//! 引用依赖包的设置（施工 PK-11，`internal/blueprint/packages.md`「配置项」第 6 条）：`[settings.<名字>]` 写
//! `from = "<前缀>.<名字>"`，不新建键：设置页在这个包那一组里也画出依赖的包声明的那一项，两边读写的是同一个键（语音助手的配置页
//! 也能设朗读的音色）。可以多写一格 `type`，装的时候要和那一项的一样。
//!
//! 读清单时只查写法（[`read`]、[`check`]、[`needs_depends`]）；指的包、那一项在不在、类型对不对要看装着的依赖，装的时候照
//! [`target`] 查，找不到的报 `bad_setting_ref`。装好以后依赖被卸了、新版里没了那一项、类型变了的，`config.schema` 照同一个
//! [`target`] 找不到，那一行不画，不报错。

use toml_edit::{Item as Node, TableLike};

use super::super::reader::Reader;
use super::super::{Code, Dependency, Manifest, Problem};
use super::{Setting, SettingKind, setting_name};

/// `type` 能写的词，同一项的 `type`。
const TYPES: [&str; 14] = [
    "bool",
    "int",
    "number",
    "option",
    "text",
    "name",
    "model",
    "persona",
    "knowledge",
    "preset",
    "effort",
    "url",
    "secret",
    "list",
];

/// 读好的一个引用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingRef {
    /// 清单里这张表的名字，在组里的是 `<组>.<名字>`（同 [`Setting::name`]）：不是键，只管画在哪一节。
    pub name: String,
    /// 指的键：`<依赖的包的前缀>.<那一项的名字>`。
    pub from: String,
    /// 写了的 `type`；没写的不比。
    pub kind: Option<String>,
    /// 清单里写在它前面的、这个包自己的最后一项的名字：设置页照它排；写在最前面的没有（排在这个包的「启用」后面）。
    pub after: Option<String>,
    /// `from` 在第几行。
    pub line: Option<usize>,
}

impl SettingRef {
    /// 在哪一组：名字的头一段，不在组里的没有（同 [`Setting::section`]）。
    pub fn section(&self) -> Option<&str> {
        self.name.split_once('.').map(|(section, _)| section)
    }

    /// `from` 拆成前缀和那一项的名字（读的时候查过有 `.`）。
    fn parts(&self) -> (&str, &str) {
        self.from.split_once('.').unwrap_or((&self.from, ""))
    }

    /// 装的时候找不到：`bad_setting_ref`，报在 `from` 那一行。
    pub fn problem(&self, miss: Miss) -> Problem {
        let at = format!("settings.{}.from", self.name);
        let (prefix, _) = self.parts();
        let why = match miss {
            Miss::NotADependency => format!("{prefix} is not the prefix of a package in [depends]"),
            Miss::NoSuchSetting => format!(
                "the package with prefix {prefix} has no setting {}",
                self.from
            ),
            Miss::WrongType => format!(
                "{} is not of type {}",
                self.from,
                self.kind.as_deref().unwrap_or_default()
            ),
        };
        Problem {
            line: self.line,
            code: Code::BadSettingRef,
            message: format!("{at}: {why}"),
            detail: at,
        }
    }
}

/// 指的那一项为什么找不到。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    /// 前缀不是 `[depends]` 里哪个装着的包的。
    NotADependency,
    /// 那个包没有这一项（组里的一项写 `<前缀>.<组>.<名字>`）。
    NoSuchSetting,
    /// 写了 `type`，和那一项的不一样。
    WrongType,
}

/// 引用 `reference` 指的那一项：在 `depends`（这个包依赖的、装着的包：编号和清单）里照前缀找包，再照名字找项，写了 `type` 的
/// 再比类型。交回声明它的包的编号和那一项。
///
/// # Errors
///
/// 找不到的原因：装的时候报 `bad_setting_ref`，装好以后只是不画。
pub fn target<'a>(
    reference: &SettingRef,
    depends: impl IntoIterator<Item = (&'a str, &'a Manifest)>,
) -> Result<(&'a str, &'a Setting), Miss> {
    let (prefix, name) = reference.parts();
    let (id, manifest) = depends
        .into_iter()
        .find(|(id, manifest)| manifest.prefix_of(id) == prefix)
        .ok_or(Miss::NotADependency)?;
    let setting = manifest
        .settings
        .iter()
        .find(|setting| setting.name == name)
        .ok_or(Miss::NoSuchSetting)?;
    match &reference.kind {
        Some(kind) if kind != word(&setting.kind) => Err(Miss::WrongType),
        _ => Ok((id, setting)),
    }
}

/// 一项的类型在清单里怎么写（几行字也是 `text`，一组字段的列表也是 `list`）。
fn word(kind: &SettingKind) -> &'static str {
    match kind {
        SettingKind::Bool => "bool",
        SettingKind::Int { .. } => "int",
        SettingKind::Number { .. } => "number",
        SettingKind::Option(_) => "option",
        SettingKind::Text { .. } | SettingKind::Lines { .. } => "text",
        SettingKind::Name => "name",
        SettingKind::Model => "model",
        SettingKind::Persona => "persona",
        SettingKind::Knowledge => "knowledge",
        SettingKind::Preset => "preset",
        SettingKind::Effort { .. } => "effort",
        SettingKind::Url => "url",
        SettingKind::Secret => "secret",
        SettingKind::List(_) | SettingKind::Record { .. } => "list",
    }
}

/// 一张表是不是引用：写了 `from` 这一格的是。`from` 是一张表的不算：那是组里一项叫 `from` 的（`[settings.<组>.from]`），
/// 以前就能这么写。
pub(super) fn is(fields: &dyn TableLike) -> bool {
    fields.get("from").is_some_and(|item| !item.is_table_like())
}

/// 读一个引用：表叫 `at`，名字 `name`；`after` 是清单里写在它前面的这个包自己的最后一项。只认 `from`、`type`。
pub(super) fn read(
    reader: &Reader<'_>,
    (name, at): (&str, &str),
    fields: &dyn TableLike,
    after: Option<&Setting>,
) -> Result<SettingRef, Problem> {
    reader.only(fields, at, super::super::fields::SETTING_REF)?;
    let item = fields.get("from").unwrap_or(&Node::None);
    let from = item.as_str().filter(|from| written(from)).ok_or_else(|| {
        let why = "must be <prefix>.<name>: a setting of a package in [depends]";
        bad(reader, Some(item), &format!("{at}.from"), why)
    })?;
    let kind = match fields.get("type") {
        None => None,
        Some(item) => Some(
            item.as_str()
                .filter(|kind| TYPES.contains(kind))
                .ok_or_else(|| {
                    reader.problem(
                        Some(item),
                        Code::BadType,
                        &format!("{at}.type"),
                        format!("{at}.type must be one of {}", TYPES.join(", ")),
                    )
                })?
                .to_string(),
        ),
    };
    Ok(SettingRef {
        name: name.to_string(),
        from: from.to_string(),
        kind,
        after: after.map(|setting| setting.name.clone()),
        line: reader.line(item),
    })
}

/// `from` 的写法：`<前缀>.<名字>` 或者 `<前缀>.<组>.<名字>`；前缀同包的编号，名字、组名同项的名字。
fn written(from: &str) -> bool {
    let Some((prefix, name)) = from.split_once('.') else {
        return false;
    };
    let mut prefix_chars = prefix.chars();
    let prefix_ok = prefix_chars
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && prefix_chars
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
        && prefix.len() <= 64;
    let names: Vec<&str> = name.split('.').collect();
    prefix_ok && names.len() <= 2 && names.iter().all(|name| setting_name(name))
}

/// 同一项引用了两次的：报在后一个。
pub(super) fn check(refs: &[SettingRef]) -> Result<(), Problem> {
    for (n, reference) in refs.iter().enumerate() {
        if refs[..n].iter().any(|seen| seen.from == reference.from) {
            let at = format!("settings.{}.from", reference.name);
            return Err(Problem {
                line: reference.line,
                code: Code::BadSettingRef,
                message: format!("{at}: {} is referred to twice", reference.from),
                detail: at,
            });
        }
    }
    Ok(())
}

/// 有引用、却没写 `[depends]` 的：引用只能指依赖的包的设置，报在第一个引用那一行。
pub(in crate::package) fn needs_depends(
    refs: &[SettingRef],
    depends: &[Dependency],
) -> Result<(), Problem> {
    match refs.first() {
        Some(first) if depends.is_empty() => {
            let at = format!("settings.{}.from", first.name);
            Err(Problem {
                line: first.line,
                code: Code::BadSettingRef,
                message: format!("{at}: only settings of packages in [depends] can be referred to"),
                detail: at,
            })
        }
        _ => Ok(()),
    }
}

/// `at` 写错了：`why` 是英文的半句。
fn bad(reader: &Reader<'_>, item: Option<&Node>, at: &str, why: &str) -> Problem {
    reader.problem(item, Code::BadSettingRef, at, format!("{at} {why}"))
}
