//! 扩展的工具结果里给人看的那一句（施工 PK-H1，`internal/blueprint/providers.md`「怎么走」第 3 条）：`tool.call` 的回应带
//! `human: {"key", "fields"?}`，`key` 指向这个包自己的 `human/<语言>.json` 里 `said` 的一句，写成 `software/<包>/<那一句的名字>`
//! （同内置工具的说法编号，`kernel/events-bodies.md`）。查过的记进结果的 `human`，同内置工具的：头照连接的语言换成字，不给模型。
//!
//! 照包的英文那一份查（每种语言没有的那一句都照英文，`human.rs`「怎么走」）：要有这一句，字段和它的占位一个不多一个不少，值都是
//! 字符串。写错的丢掉这一格、记一行 `WARN tool human dropped`（`why` 是 `shape`、`not_own`、`unknown`、`fields` 之一），结果别的
//! 照常，不算出错。

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;

use miyu_kernel::event::Said;
use miyu_store::human::{FALLBACK, Human};
use miyu_tool::Done;

use super::remote::Stores;

/// 包 `package` 的说法编号的前缀：`software/<包>`，同资源目录里出厂包的（`Human::load`）。
pub(crate) fn prefix(package: &str) -> String {
    format!("software/{package}")
}

/// 照包 `package` 自己的字查工具 `tool` 回应里的 `human`：合的记进 `done.human`，写错的丢掉、记一行。没写的照原样交回。碰磁盘：
/// 在阻塞线程里读包的字。
pub(super) async fn vetted(
    stores: &Stores,
    package: &str,
    tool: &str,
    mut done: Done,
    human: Option<Value>,
) -> Done {
    let Some(human) = human else {
        return done;
    };
    let dir = stores.core.upgrade().and_then(|core| {
        core.system_packages()
            .iter()
            .find(|found| found.id == package)
            .map(miyu_store::packages::Found::files_dir)
    });
    let package_id = package.to_string();
    let checked = tokio::task::spawn_blocking(move || check(&package_id, dir, human)).await;
    match checked {
        Ok(Ok(said)) => done.human = Some(said),
        Ok(Err(why)) => {
            tracing::warn!(target: "miyu::endpoint", package, tool, why, "tool human dropped");
        }
        Err(error) => {
            tracing::error!(target: "miyu::endpoint", panic = error.is_panic(), "tool human check panicked");
        }
    }
    done
}

/// 查一句：合的交回说法，不合的交回为什么（运行日志那一格的值）。`dir` 是包文件夹，找不到这个包的是空的（当没有这一句）。
fn check(package: &str, dir: Option<PathBuf>, human: Value) -> Result<Said, &'static str> {
    let said: Said = serde_json::from_value(human).map_err(|_| "shape")?;
    vet(package, dir, &said)?;
    Ok(said)
}

/// 查包 `package` 的一句说法 `said`（扩展的通知 `notice.post` 也照它查，施工 VL-1）：编号是自己包的、包的英文那一份里有这一句、
/// 字段和它的占位一个不多一个不少。不合的交回为什么：`not_own`、`unknown`、`fields`。碰磁盘：读包的字。
pub(crate) fn vet(package: &str, dir: Option<PathBuf>, said: &Said) -> Result<(), &'static str> {
    let prefix = prefix(package);
    let own = said
        .key
        .strip_prefix(prefix.as_str())
        .is_some_and(|rest| rest.len() > 1 && rest.starts_with('/'));
    if !own {
        return Err("not_own");
    }
    let words = dir
        .and_then(|dir| Human::default().with_phrases(&dir, &prefix, FALLBACK).ok())
        .unwrap_or_default();
    let wanted: BTreeSet<&str> = words
        .fields(&said.key)
        .ok_or("unknown")?
        .into_iter()
        .collect();
    let given: BTreeSet<&str> = said.fields.keys().map(String::as_str).collect();
    if wanted != given {
        return Err("fields");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
