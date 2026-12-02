//! `config.schema` 里引用依赖包设置的那几行（施工 PK-11，`internal/blueprint/config.md`「协议」、`packages.md`「配置项」第 6 条）：
//! 清单写了 `[settings.<名字>] from = "<前缀>.<名字>"` 的包，它那一组里多一行，格子同被引用的那一项（键还是那一项的键，头改的时候
//! 写它），只是 `package`、`group` 换成这个包，`section` 换成引用写在的那一组（不在组里的不写），另带 `declared_by`：声明这一项的包。
//! 这一行排在清单里写在引用前面的那一项后面，写在最前面的排在这个包的「启用」后面。
//!
//! 照核心手里装着的包现拼，找法同装之前查的（`packages/setting_refs.rs`）；找不到的（依赖卸了、新版里没了那一项、类型变了）、
//! 被引用的那一项不在配置清单里的（那个包的程序不在，配置项没进）不画，不报错。写了 `keys` 的请求不带这几行：问的是那几项本身。

use std::collections::BTreeMap;

use serde_json::{Value, json};

use miyu_config::Item;
use miyu_config::package::enabled::item_for;
use miyu_config::package::settings::target;
use miyu_store::packages::Found;

use crate::Core;

/// 一行引用：画在哪个包那一组、哪一节，声明那一项的是哪个包。
pub(super) struct Placed {
    package: String,
    section: Option<String>,
    declared_by: String,
}

/// 装着的包的引用：排在哪一项后面（键）到这几行（被引用的键和画在哪），照清单写的先后。
pub(super) struct Shared(BTreeMap<String, Vec<(String, Placed)>>);

impl Shared {
    /// 照核心手里装着的包拼。
    pub(super) fn new(core: &Core) -> Shared {
        let packages = core.system_packages();
        let installed: Vec<&Found> = packages.iter().collect();
        let mut after: BTreeMap<String, Vec<(String, Placed)>> = BTreeMap::new();
        for (id, manifest) in crate::packages::manifests(&packages) {
            if manifest.setting_refs.is_empty() {
                continue;
            }
            let prefix = manifest.prefix_of(id);
            let depends = crate::packages::setting_refs::dependencies(&installed, manifest);
            for reference in &manifest.setting_refs {
                let Ok((owner, _)) = target(reference, depends.iter().copied()) else {
                    continue;
                };
                let anchor = match &reference.after {
                    Some(name) => format!("{prefix}.{name}"),
                    None => item_for(id).key.to_string(),
                };
                let placed = Placed {
                    package: id.to_string(),
                    section: reference.section().map(str::to_string),
                    declared_by: owner.to_string(),
                };
                after
                    .entry(anchor)
                    .or_default()
                    .push((reference.from.clone(), placed));
            }
        }
        Shared(after)
    }

    /// 把引用的那几行接在各自前面那一项后面：交回每一行，引用的那几行带着画在哪。被引用的那一项在 `all`（配置清单）里找。
    pub(super) fn weave<'a>(
        &'a self,
        items: Vec<&'a Item>,
        all: &'a [Item],
    ) -> Vec<(&'a Item, Option<&'a Placed>)> {
        let mut rows = Vec::with_capacity(items.len());
        for item in items {
            rows.push((item, None));
            for (key, placed) in self.0.get(item.key).into_iter().flatten() {
                if let Some(target) = all.iter().find(|one| one.key == key) {
                    rows.push((target, Some(placed)));
                }
            }
        }
        rows
    }
}

impl Placed {
    /// 画在哪一组：引用它的那个包的编号。
    pub(super) fn group(&self) -> &str {
        &self.package
    }

    /// 被引用的那一项的样子 `one` 换上画在哪、谁声明的。
    pub(super) fn dress(&self, one: &mut Value) {
        one["package"] = json!(self.package);
        one["group"] = json!(self.package);
        match &self.section {
            Some(section) => one["section"] = json!(section),
            None => {
                if let Some(map) = one.as_object_mut() {
                    map.remove("section");
                }
            }
        }
        one["declared_by"] = json!(self.declared_by);
    }
}
