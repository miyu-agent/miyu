//! 不认识的命令是哪个包带的（施工 CL-7、PK-12）：`miyu web`、`miyu im` 这类命令由软件包加，没装、停用了的时候敲了是「未知命令」。
//! 先照本机装着的包的清单找：带这个命令（`[command]`）、又被人停用了的（同转交时不算的那些，[`super::switched_off`]），提示
//! 用 `miyu pkg enable` 启用它；没有的再照本机存着的软件源索引找哪个包提供这个命令（索引的 `provides.command`），提示去装它。
//!
//! 只是提示：不连核心、不去网上拿，本机存着的索引不验签名（谁改了也只是提示错一个包名，装的时候核心照旧验）。官方的
//! （`state/packages/.sync/`）先找，再照名字找配置里另加的源（`state/packages/.sources/<名字>/`）。装着、开着的包带的命令照常
//! 转交，走不到这里；清单读不成的不算它带了什么，照索引说。

use std::path::Path;

use serde_json::Value;

use miyu_store::env::Env;
use miyu_store::packages::Packages;
use miyu_store::resources::ResourceRoot;
use miyu_store::root::DataRoot;

/// 不认识的命令是谁带的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offered {
    /// 装着、但停用了的包（施工 PK-12）：它的编号。
    Off(String),
    /// 没装、本机存着的软件源索引里有的包（施工 CL-7）：它的编号。
    Installable(String),
}

/// 命令 `name` 是谁带的：先找装着、停用了的包，再找本机存着的软件源索引；数据根找不到、哪儿都没有它的没有。
pub fn offering(name: &str) -> Option<Offered> {
    let env = Env::current();
    if let Some(id) = switched_off_with(&env, name) {
        return Some(Offered::Off(id));
    }
    let root = DataRoot::locate(&env).ok()?;
    offering_under((&root.official_feed(), &root.other_feeds()), name).map(Offered::Installable)
}

/// 两层里装着的包（找法同 [`super::added`]）里，被人停用了、清单的 `[command]` 带命令 `name` 的那个的编号；数据根、资源目录
/// 找不到的、哪个都不是的没有。
pub(crate) fn switched_off_with(env: &Env, name: &str) -> Option<String> {
    let (Ok(root), Ok(resources)) = (DataRoot::locate(env), ResourceRoot::locate(env)) else {
        return None;
    };
    let off = super::switched_off(&root);
    if off.is_empty() {
        return None;
    }
    Packages::system(&resources, &root)
        .read()
        .into_iter()
        .filter(|found| off.contains(&found.id))
        .find(|found| {
            found
                .read
                .as_ref()
                .is_ok_and(|manifest| manifest.commands.iter().any(|command| command.name == name))
        })
        .map(|found| found.id)
}

/// 同 [`offering`] 的后一半，官方的索引在 `official` 下面，别的源一个一个目录在 `others` 下面（位置照
/// [`DataRoot::official_feed`]、[`DataRoot::other_feeds`]）。
pub(crate) fn offering_under((official, others): (&Path, &Path), name: &str) -> Option<String> {
    let mut indexes = vec![official.join("index.json")];
    if let Ok(entries) = std::fs::read_dir(others) {
        let mut sources: Vec<_> = entries
            .flatten()
            .map(|entry| entry.path().join("index.json"))
            .collect();
        sources.sort();
        indexes.extend(sources);
    }
    indexes.iter().find_map(|path| {
        let text = std::fs::read_to_string(path).ok()?;
        offered_in(&serde_json::from_str(&text).ok()?, name)
    })
}

/// 一份索引 `index` 里提供命令 `name` 的包：照索引里的先后，第一个。
fn offered_in(index: &Value, name: &str) -> Option<String> {
    index["packages"].as_array()?.iter().find_map(|entry| {
        let commands = entry["provides"]["command"].as_array()?;
        commands
            .iter()
            .any(|command| command.as_str() == Some(name))
            .then(|| entry["id"].as_str().map(str::to_string))
            .flatten()
    })
}

#[cfg(test)]
mod tests;
