//! 一个软件包印成一行（`internal/blueprint/cli/pkg.md`「样子」）：`<编号>  <名字>`，照编号排（卸掉了的出厂的核心排在最后，这里
//! 照编号排进去），编号照最长的那个对齐；卸掉了的出厂的后面接「已卸载」，关着的接「已关闭」（施工 UX-1 补），写错的没有名字、接它哪里不对。只放人要的：种类、哪一层、版本、功能不印（2026-10-08 项目主人定的设计原则）。

use std::io::Write;

use serde_json::Value;

use super::PkgPlan;
use crate::ask::Format;
use crate::language::Language;
use crate::shown::say;

/// `list` 的回应印出来（施工 PK-12 从 `pkg.rs` 挪过来）：`json` 的原样印那一串；`text` 的一行一个。
pub(super) fn print(result: &Value, plan: &PkgPlan, out: &mut dyn Write) {
    let packages = result["packages"].as_array().cloned().unwrap_or_default();
    match plan.args.format {
        Format::Json => say(out, &Value::Array(packages).to_string()),
        Format::Text => super::lines(out, listed(&packages, &plan.language)),
    }
}

/// 核心回的那一串（`package.list` 的 `packages`），一个一行，不带换行。
pub(crate) fn listed(packages: &[Value], language: &Language) -> Vec<String> {
    let id = |package: &Value| package["package"].as_str().unwrap_or_default().to_string();
    let mut packages: Vec<&Value> = packages.iter().collect();
    packages.sort_by_key(|package| id(package));
    let width = packages
        .iter()
        .map(|package| id(package).chars().count())
        .max()
        .unwrap_or(0);
    packages
        .iter()
        .map(|package| {
            let package = *package;
            let shadowed = &package["shadowed"];
            if shadowed.is_object() {
                let version = shadowed["version"].as_str().unwrap_or_default();
                let mark = language.shadowed_mark(
                    shadowed["by"].as_str().unwrap_or_default(),
                    shadowed["over"].as_str(),
                );
                return format!("{:width$}  {version}{mark}", id(package))
                    .trim_end()
                    .to_string();
            }
            let name = package["name"].as_str().unwrap_or_default();
            let mut row = format!("{:width$}  {name}", id(package));
            if package["removed"].as_bool() == Some(true) {
                row.push_str(language.removed_mark());
            } else if package["enabled"].as_bool() == Some(false) {
                row.push_str(language.off_mark());
            } else if let Some(problem) = package["problem"].as_str() {
                row.push_str(&language.broken_mark(problem));
            }
            row.trim_end().to_string()
        })
        .collect()
}
