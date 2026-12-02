//! 引用依赖包的设置（施工 PK-11，`internal/blueprint/packages.md`「配置项」第 6 条）：清单 `[settings.<名字>] from` 指的是哪一项，
//! 照装着的依赖找（`miyu_config::package::settings::target`）。装之前找不到的报 `bad_setting_ref`（[`wrong`]）；`config.schema`
//! 照同一个找法画（`config/shared.rs`），找不到的不画。

use miyu_config::package::settings::target;
use miyu_config::package::{Manifest, Problem};
use miyu_store::packages::Found;

/// 清单 `manifest` 依赖的、在 `installed` 里读成了的包：编号和清单，照 `[depends]` 写的先后。版本下限不看：够不够归依赖那一条管。
pub(crate) fn dependencies<'a>(
    installed: &[&'a Found],
    manifest: &Manifest,
) -> Vec<(&'a str, &'a Manifest)> {
    manifest
        .depends
        .iter()
        .filter_map(|dep| {
            let one: &'a Found = installed.iter().copied().find(|one| one.id == dep.id)?;
            Some((one.id.as_str(), one.read.as_ref().ok()?))
        })
        .collect()
}

/// 要装的清单 `manifest` 里头一个找不到的引用：`bad_setting_ref`，报在它 `from` 那一行。`installed` 是装着的别的包。
pub(super) fn wrong(installed: &[&Found], manifest: &Manifest) -> Option<Problem> {
    let depends = dependencies(installed, manifest);
    manifest.setting_refs.iter().find_map(|reference| {
        target(reference, depends.iter().copied())
            .err()
            .map(|miss| reference.problem(miss))
    })
}
