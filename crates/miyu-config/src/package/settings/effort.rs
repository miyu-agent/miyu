//! 选思考强度（施工 PC-5，`internal/blueprint/packages.md`「配置项」的 `model` 那一行，设计 53 第四节）：`type = "effort"` 的项
//! 写 `model = "<这个包的一项>"`，指它跟着的那个 `type = "model"` 的项，写法同 `shown_when` 的键（不在组里的写名字，组里的写
//! `<组>.<名字>`，不写前缀）。头照那一项现在选的模型、`model.list` 里它的档位画下拉；核心只查指得对不对，值只查写法。
//!
//! 读类型时只读 `model` 这一格（[`model`]）；指的是哪一项要读完全部的项才知道（指后面写的也行），照 [`check`] 查。

use toml_edit::{Item as Node, TableLike};

use super::super::reader::Reader;
use super::super::{Code, Problem};
use super::{Setting, SettingKind};

/// `model` 那一格：要是字，交回写的名字；没写、不是字的报 `bad_effort_model`。
pub(super) fn model(
    reader: &Reader<'_>,
    at: &str,
    fields: &dyn TableLike,
    node: &Node,
) -> Result<String, Problem> {
    let item = fields.get("model");
    item.and_then(Node::as_str)
        .map(str::to_string)
        .ok_or_else(|| located(reader, item.or(Some(node)), at, "must name a model setting"))
}

/// 一组字段的字段不能是 `effort`（`field` 是字段，`item` 是 `type` 那一格）：报 `bad_type`。别的照常往下读。
pub(super) fn not_a_field(
    reader: &Reader<'_>,
    at: &str,
    item: &Node,
    field: bool,
) -> Result<(), Problem> {
    if field && item.as_str() == Some("effort") {
        return Err(reader.problem(
            Some(item),
            Code::BadType,
            &format!("{at}.type"),
            format!("{at}.type: a field of a record cannot be effort"),
        ));
    }
    Ok(())
}

/// 每一个 `effort` 项的 `model` 指的是这个包自己的一项 `type = "model"`：不是它自己、不是列表、不是一组字段里的字段。
/// `table` 是整张 `[settings]`，报错时照它找回 `model` 那一格的行号。
pub(super) fn check(
    reader: &Reader<'_>,
    table: &dyn TableLike,
    settings: &[Setting],
) -> Result<(), Problem> {
    for setting in settings {
        let SettingKind::Effort { model } = &setting.kind else {
            continue;
        };
        let why = if *model == setting.name {
            "is this setting itself".to_string()
        } else {
            match settings.iter().find(|one| one.name == *model) {
                Some(Setting {
                    kind: SettingKind::Model,
                    ..
                }) => continue,
                Some(Setting {
                    kind: SettingKind::List(_),
                    ..
                }) => format!("{model} is a list, not a model setting"),
                Some(_) => format!("{model} is not of type model"),
                None if in_a_record(settings, model) => {
                    format!("{model} is a field of a record, not a setting")
                }
                None => format!("{model} is not a setting of this package"),
            }
        };
        let at = format!("settings.{}", setting.name);
        return Err(located(reader, cell(table, &setting.name), &at, &why));
    }
    Ok(())
}

/// `<列表>.<字段>` 是不是这个包里一组字段的列表的一个字段。
fn in_a_record(settings: &[Setting], model: &str) -> bool {
    let Some((list, field)) = model.split_once('.') else {
        return false;
    };
    settings.iter().any(|one| match &one.kind {
        SettingKind::List(element) if one.name == list => matches!(
            element.as_ref(),
            SettingKind::Record { fields, .. } if fields.iter().any(|one| one.name == field)
        ),
        _ => false,
    })
}

/// 项 `name`（组里的是 `<组>.<名字>`）那张表的 `model` 那一格。
fn cell<'a>(table: &'a dyn TableLike, name: &str) -> Option<&'a Node> {
    let mut current = table;
    for part in name.split('.') {
        current = current.get(part)?.as_table_like()?;
    }
    current.get("model")
}

/// `<at>.model` 写错了：`why` 是英文的半句；`item` 是那一格（找不回来的不带行号）。
fn located(reader: &Reader<'_>, item: Option<&Node>, at: &str, why: &str) -> Problem {
    reader.problem(
        item,
        Code::BadEffortModel,
        &format!("{at}.model"),
        format!("{at}.model: {why}"),
    )
}
