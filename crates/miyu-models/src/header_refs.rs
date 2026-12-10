//! 手写的另配的头里引用的密钥、环境变量（施工 PH-1 补，`internal/blueprint/models.md` 的 `headers`，`config.md` 第九条第 5 条）：
//! 和 `key` 一样，引用的密钥进 `secret.list` 的 `used_by`（[`used`]），取不到的报 `unknown_secret`、`env_not_set` 警告
//! （[`missing`]）。
//!
//! `miyu-config` 只认写成 `{ secret = … }`、`{ env = … }` 的值（`secret::used`、`secret::missing`）；头是文字的列表，引用写在
//! 模板里（[`crate::headers::references`]），所以由这里照模板认，端点把两样并在一起（`miyu-endpoint` 的 `secrets.rs`、`config.rs`）。

use miyu_config::parse::Parsed;
use miyu_config::problem::{Code, Problem};
use miyu_config::secret::Reference;
use miyu_config::{Layer, Value, Values};

use crate::headers;

/// 手写的另配的头那一项。
pub const ITEM: &str = "providers.<id>.headers";

/// 最终值 `values` 里头模板引用的密钥：密钥的名字和引用它的真的键（`providers.<编号>.headers`），照供应商的编号排。同一个键里引用
/// 几次的只算一次。
pub fn used(values: &Values) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for id in crate::provider::configured(values) {
        let key = miyu_config::key::fill(ITEM, &[&id]);
        for reference in references(values.get(&key)) {
            if let Reference::Secret(name) = reference {
                found.push((name, key.clone()));
            }
        }
    }
    found
}

/// 一层配置 `parsed` 里头模板引用的密钥、环境变量取不取得到：没设的密钥报 `unknown_secret`，没设的环境变量报 `env_not_set`，
/// 都是警告，带着名字（同 `miyu_config::secret::missing`）。只看这一层算数的；问题里不记原文（值里可能另写着令牌），只记名字。
pub fn missing(
    parsed: &Parsed,
    layer: Layer,
    secret: &dyn Fn(&str) -> bool,
    env: &dyn Fn(&str) -> bool,
) -> Vec<Problem> {
    let mut found = Vec::new();
    for (key, entry) in &parsed.entries {
        if !entry.counts || entry.item != ITEM {
            continue;
        }
        for reference in references(Some(&entry.value)) {
            let (code, name) = match &reference {
                Reference::Secret(name) if !secret(name) => (Code::UnknownSecret, name),
                Reference::Env(name) if !env(name) => (Code::EnvNotSet, name),
                _ => continue,
            };
            let mut problem = Problem::item(code, layer, key, entry.at, "");
            problem.got = None;
            problem.name = Some(name.clone());
            found.push(problem);
        }
    }
    found
}

/// 一格头的值（文字的列表）里引用的密钥、环境变量，去掉重复的，照第一次出现的先后。
fn references(value: Option<&Value>) -> Vec<Reference> {
    let mut found: Vec<Reference> = Vec::new();
    let Some(Value::List(entries)) = value else {
        return found;
    };
    for entry in entries.iter() {
        if let Value::Text(text) = entry {
            for reference in headers::references(text.as_ref()) {
                if !found.contains(&reference) {
                    found.push(reference);
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
