//! 卸掉一个包以后忘掉它的配置项（施工 F-8 中下补，设计 `31-软件包.md` 第三节第 3 条、定了的 H）：配置里这个包
//! 的几项照原文删掉（`miyu_config::edit` 的 `Unset`），走 `config.set` 那一条写盘、记日志、推 `config.changed` 的路，改的人记成
//! 主人。项目目录里的 `.miyu/config.toml` 在别人的仓库里，不碰；密钥文件不碰（一条密钥可能别处也在引用）。
//! 删不掉的那一项（写成了别的样子）跳过；写不进的记一行，不算卸失败。

use miyu_config::Layer;
use miyu_config::edit::{self, Change};
use miyu_kernel::origin::{By, Person};
use miyu_store::config_file::{self, ConfigText, WriteError};

use super::TARGET;
use super::observe::observe;
use super::push::Via;
use super::set::{TRIES, done};
use crate::Core;

/// 配置里删掉 `keys`（真的键，例如 `onebot.listen`）。
pub(crate) fn forget(core: &Core, keys: &[String]) {
    if keys.is_empty() {
        return;
    }
    edit_system(core, |text| {
        keys.iter().fold(text.to_string(), |text, key| {
            edit::apply(&text, Change::Unset(key)).unwrap_or(text)
        })
    });
}

/// 照 `edit` 改系统配置的字，走 `config.set` 那一条写盘、记日志、推 `config.changed` 的路，改的人记成主人（卸包忘掉配置项；
/// 施工 RW-1 起来时并进旧键也用它）。还没有这份文件的、`edit` 交回的和原来一样的，不写；撞上手改的照新读的字重来，最多
/// [`TRIES`] 次；写不进的记一行。交回写成了没有。
pub(crate) fn edit_system(core: &Core, mut edit: impl FnMut(&str) -> String) -> bool {
    let by = By::Person(Person::default());
    let layer = Layer::System;
    let mut config = core.config();
    for _ in 0..TRIES {
        observe(core, &mut config, layer);
        let file = config.file();
        if file.version.is_none() {
            return false;
        }
        let text = edit(&file.text);
        if text == file.text {
            return false;
        }
        let bytes = config_file::bytes(&text, file.bom);
        match config_file::write(&file.path, &bytes, file.version.as_deref()) {
            Ok(()) => {
                let written = ConfigText {
                    version: config_file::version(&bytes),
                    text,
                    bom: file.bom,
                };
                done(core, &mut config, layer, written, (Via::Set, by), None);
                return true;
            }
            Err(WriteError::Changed) => {}
            Err(WriteError::Io(error)) => {
                tracing::warn!(target: TARGET, file = %file.shown, error = %error, "config not written");
                return false;
            }
        }
    }
    false
}

/// `keys` 里配置写了的那几个，照 `keys` 的先后（施工 F-8 下补：卸之前看一眼，说要一并删掉几项）。
pub(crate) fn present(core: &Core, keys: &[String]) -> Vec<String> {
    let mut config = core.config();
    let texts: Vec<String> = [Layer::System]
        .into_iter()
        .map(|layer| {
            observe(core, &mut config, layer);
            config.file().text.clone()
        })
        .collect();
    keys.iter()
        .filter(|key| {
            texts
                .iter()
                .any(|text| edit::apply(text, Change::Unset(key)).is_ok_and(|after| after != *text))
        })
        .cloned()
        .collect()
}

/// 配置里已经卸掉的包 `id` 留下的键（施工 PK-5补，`config/left.rs`）：先照盘上现在的重读，照文件里的先后。
pub(crate) fn left_by(core: &Core, id: &str) -> Vec<String> {
    let mut config = core.config();
    observe(core, &mut config, Layer::System);
    config
        .file()
        .leftover
        .iter()
        .filter(|(_, owner)| owner == id)
        .map(|(key, _)| key.clone())
        .collect()
}
