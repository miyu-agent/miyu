//! 软件包列表里的一项（`package.list`、`package.changed` 的 `entry`、装卸开关的回应共用，施工 U23 下上从 `packages.rs` 挪出来：
//! 那一份到了 500 行）。每一项带了哪几样（`provides`，施工 PV-2）照 [`miyu_source::provides::of`] 算，同软件源索引。

use serde_json::{Value, json};

use miyu_config::Words;
use miyu_config::package::Page;
use miyu_store::human::Human;
use miyu_store::packages::{Found, Issue, Packages};

use super::{depends, fill, mismatch, sentence, services, status};
use crate::Core;

/// 一项。`removed` 是卸掉了的出厂的包（带 `removed: true`）。依赖缺没缺照 `installed` 认。
pub(super) fn listed(
    core: &Core,
    found: &Found,
    (places, installed): (&Packages, &[Found]),
    words: &Human,
    language: &str,
    removed: bool,
) -> Value {
    let mut item = json!({"package": found.id, "layer": found.layer.as_str()});
    if removed {
        item["removed"] = json!(true);
    }
    if let Some(fallback) = found.overlay_fallback {
        item["overlay_fallback"] = json!(fallback.as_str());
        if fallback.is_warning() {
            tracing::warn!(
                target: super::TARGET,
                package = found.id.as_str(),
                reason = fallback.as_str(),
                "managed overlay fell back to shipped package"
            );
        }
    }
    match &found.read {
        Ok(manifest) => {
            fill::fill(&mut item, &found.id, manifest, language);
            fill::origin(&mut item, found, places);
            services::fill(core, &found.id, manifest, &mut item);
            // 带了哪几样（施工 PV-2）：同软件源索引那一格、同一个函数，照包文件夹现算；什么都没带的也写 `{}`，同索引。
            item["provides"] = json!(miyu_source::provides::of(manifest, &found.files_dir()));
            // 施工 F-6 上（`package-pages.md`）：状态、开关、后台页。
            item["status"] = json!(status::status(core, found, manifest, removed));
            // 依赖的包缺了（施工 F-11）：不起，写明缺谁。
            let missing = depends::missing(&installed.iter().collect::<Vec<_>>(), manifest);
            if !removed && !missing.is_empty() {
                item["status"] = json!("depends_missing");
                item["missing"] = json!(missing);
            }
            let shipped = found.layer == miyu_store::packages::Layer::Shipped;
            if let Some(on) = status::enabled(core, &found.id, manifest, shipped, removed) {
                item["enabled"] = json!(on);
            }
            // 包自带的图标（施工 F-18 上）：合规矩的带版本，图用 `package.logo` 读；没写、不合的不带。
            if let Some(logo) = super::logo::of(found, manifest) {
                item["logo"] = json!(logo.version);
            }
            if status::page(found, manifest) {
                item["page"] = json!(true);
                // 后台页由程序自己起的服务给（施工 BP-1）：头照它跳过去，不放进框里。
                if manifest.page == Some(Page::Server) {
                    item["page_server"] = json!(true);
                }
                // 托盘入口（施工 TR-2）：跟着后台页，入口不在的不带；名字照连接的语言挑。
                if let Some(name) = manifest
                    .tray
                    .as_ref()
                    .and_then(|tray| crate::personas::pick(tray, language))
                {
                    item["tray"] = json!({ "name": name });
                }
            }
            item["state"] = json!(places.state_dir(&found.id).to_string_lossy());
            // 装的时刻（施工 PG-1：预设页照装的先后排）：本地库只记装进家目录的，出厂的没有。
            if let Some(at) =
                miyu_store::packages::local::installed(&places.local_root(), &found.id)
            {
                item["installed_at"] = json!(at);
            }
            if let Some(range) = mismatch(manifest) {
                item["code"] = json!("protocol_mismatch");
                item["problem"] = json!(sentence(words, "protocol_mismatch", &range));
            }
        }
        // 被上面一层盖住（施工 SD-1；SD-1补 起这一格叫 `shadowed`，`covered` 是 F-9 补「MCP 服务全被同名自制服务替代」）：不算错，
        // 说被哪一层盖住、两边的版本、这一份新不新。
        Err(Issue::Covered { by, version }) => {
            let (over, newer) = super::cover(installed, &found.id, version.as_deref());
            item["shadowed"] =
                json!({"by": by.as_str(), "version": version, "over": over, "newer": newer});
        }
        Err(Issue::Wrong(problem)) => {
            item["code"] = json!(problem.code.as_str());
            item["problem"] = json!(
                sentence(words, problem.code.as_str(), &problem.detail)
                    .unwrap_or_else(|| problem.message.clone())
            );
            if let Some(line) = problem.line {
                item["line"] = json!(line);
            }
        }
        Err(Issue::Unreadable(error)) => {
            item["code"] = json!("unreadable");
            item["problem"] = json!(
                Words::sentence(words, "config/unreadable", &[("why", &error.to_string())])
                    .unwrap_or_else(|| error.to_string())
            );
        }
    }
    item
}
