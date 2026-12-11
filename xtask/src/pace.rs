//! 每个方法答得快不快（施工 CB-1，`internal/blueprint/protocol.md`「一个连接」第 1 条）：一条连接上的请求照顺序答，一个慢的
//! 会压住这条连接后面的所有请求（网页整页只有一条连接）。代码里分发的每个方法都要有归属：要么在
//! `crates/miyu-endpoint/src/methods/later.rs` 里（在后台答，照参数分的也算），要么登记在 [`PATH`] 的一组里，那一组写明为什么
//! 照顺序答不会压住连接（快的理由，或者量过的数）。两边都没写的、写了两遍的、登记了代码里没有的都报。算在「文档」那一项里。
//!
//! 代码这一头照协议参考那一套找（`reference.rs`，同 `rights.rs`）；`later.rs` 这一头认测试以外样子是方法名的字符串字面量。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use toml_edit::DocumentMut;

use crate::reference;

/// 登记表在仓库里的位置。
pub const PATH: &str = "crates/miyu-endpoint/src/methods/pace.toml";

/// 在后台答的名单在仓库里的位置。
pub const LATER: &str = "crates/miyu-endpoint/src/methods/later.rs";

/// 查登记，交回问题。
pub fn check(root: &Path) -> Vec<String> {
    let mut served = BTreeSet::new();
    for dir in reference::SOURCES {
        if let Err(e) = reference::scan_dir(&root.join(dir), &mut served, false) {
            return vec![format!("读不了 {dir}：{e}")];
        }
    }
    let later = match std::fs::read_to_string(root.join(LATER)) {
        Ok(text) => named(&text),
        Err(e) => return vec![format!("读不了 {LATER}：{e}")],
    };
    let (groups, mut problems) = match std::fs::read_to_string(root.join(PATH)) {
        Ok(text) => groups(&text),
        Err(e) => return vec![format!("读不了 {PATH}：{e}")],
    };
    problems.extend(compare(&served, &later, &groups));
    problems
}

/// `later.rs` 里写着的方法名：测试以外的字符串字面量里样子是方法名的。
fn named(text: &str) -> BTreeSet<String> {
    let text = text.split("#[cfg(test)]").next().unwrap_or_default();
    text.split('"')
        .skip(1)
        .step_by(2)
        .filter(|literal| reference::is_method(literal))
        .map(str::to_string)
        .collect()
}

/// 登记表里的方法，各在第几组（从 1 数）；同时交回写法上的问题：读不成、一组没写 `why` 或者 `methods` 是空的、方法不是
/// 字符串、同一个方法登记了两遍。
fn groups(text: &str) -> (BTreeMap<String, usize>, Vec<String>) {
    let mut found = BTreeMap::new();
    let mut problems = Vec::new();
    let document = match text.parse::<DocumentMut>() {
        Ok(document) => document,
        Err(e) => return (found, vec![format!("{PATH}：读不成 TOML：{e}")]),
    };
    let Some(tables) = document
        .get("quick")
        .and_then(|item| item.as_array_of_tables())
    else {
        return (found, vec![format!("{PATH}：没有 [[quick]] 组")]);
    };
    for (n, table) in tables.iter().enumerate() {
        let n = n + 1;
        let why = table
            .get("why")
            .and_then(|item| item.as_str())
            .unwrap_or("");
        if why.trim().is_empty() {
            problems.push(format!(
                "{PATH}：第 {n} 组没写 why（为什么照顺序答不会压住连接）"
            ));
        }
        let methods = table.get("methods").and_then(|item| item.as_array());
        if methods.is_none_or(toml_edit::Array::is_empty) {
            problems.push(format!("{PATH}：第 {n} 组的 methods 是空的"));
        }
        for value in methods.into_iter().flatten() {
            let Some(method) = value.as_str() else {
                problems.push(format!("{PATH}：第 {n} 组有一项不是字符串"));
                continue;
            };
            if let Some(first) = found.insert(method.to_string(), n) {
                problems.push(format!(
                    "{PATH}：{method} 登记了两遍（第 {first} 组、第 {n} 组）"
                ));
            }
        }
    }
    (found, problems)
}

/// 代码里分发的 `served`、在后台答的 `later`、登记成照顺序答的 `quick`：对不上的地方。
fn compare(
    served: &BTreeSet<String>,
    later: &BTreeSet<String>,
    quick: &BTreeMap<String, usize>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for name in served {
        if !later.contains(name) && !quick.contains_key(name) {
            problems.push(format!(
                "{PATH}：代码里分发的 {name} 没有归属：可能慢的（碰大量磁盘、网络、外部进程，或者要等别的活）写进 {LATER} \
                 在后台答，快的登记进这张表、写明为什么快"
            ));
        }
    }
    for name in quick.keys() {
        if later.contains(name) {
            problems.push(format!(
                "{PATH}：{name} 已经在 {LATER} 里在后台答，这里不用再登记（照参数分的写在那边的条件里）"
            ));
        } else if !served.contains(name) {
            problems.push(format!("{PATH}：登记的 {name} 代码里没有分发"));
        }
    }
    problems
}

#[cfg(test)]
mod tests;
