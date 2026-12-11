//! 会话列表里列哪些会话（施工 VL-1，`internal/blueprint/venues.md`「会话列表里的场所会话」）：本机的都列；场所会话只列软件包在
//! 清单里声明了 `[connection] sessions` 的平台上的，那一项带 `listed_by`（声明它的包）。核心不认识哪个包：照装着的包的清单现算，
//! 以前造的会话不用迁。`session.list`、订阅的回应、`sessions.changed` 共用这一份；她的 `sessions` 工具、`history` 不用它，照旧只看
//! 本机的。
//!
//! 声明它的包同时声明了这个平台上的主人（`[connection] owner`，VL-1 补）的，人的头能在没关起来的那几个会话里当那个主人说话、
//! 说命令（`venues.rs` 的 `as_owner`），列表那一项另写 `operable: true`。

use std::collections::BTreeMap;
use std::path::Path;

use miyu_kernel::event::Body;
use miyu_kernel::id::ExternalId;

use crate::Core;
use crate::venues::platform_of;

/// 声明了的平台 → 声明它的包、它在这个平台上声明的主人（没有的是空的）。
#[derive(Debug, Clone, Default)]
pub(crate) struct Shown(BTreeMap<String, (String, Option<ExternalId>)>);

impl Shown {
    /// 这一刻装着的包（关了的也算，同 `platforms_of_package`）里清单写了 `sessions` 的，它们的每一个平台。几个包声明同一个
    /// 平台的照包编号排在前的那个：先后定了，列表那一项不跟着装包的先后变。主人只认那个包自己声明在这个平台上的。
    pub(crate) fn of(core: &Core) -> Shown {
        let mut shown: BTreeMap<String, (String, Option<ExternalId>)> = BTreeMap::new();
        for found in core.system_packages().iter() {
            let Some(connection) = found
                .read
                .as_ref()
                .ok()
                .and_then(|manifest| manifest.connection.as_ref())
                .filter(|connection| connection.sessions.is_some())
            else {
                continue;
            };
            for platform in &connection.platforms {
                let owner = connection
                    .owner
                    .as_deref()
                    .filter(|owner| platform_of(owner) == Some(platform.as_str()))
                    .and_then(|owner| ExternalId::parse(owner).ok());
                let earlier = shown
                    .get(platform)
                    .is_some_and(|(by, _)| by.as_str() < found.id.as_str());
                if !earlier {
                    shown.insert(platform.clone(), (found.id.clone(), owner));
                }
            }
        }
        Shown(shown)
    }

    /// 场所 `venue` 的会话由哪个包声明列进来：本机的、平台没人声明的没有。
    pub(crate) fn by(&self, venue: &str) -> Option<&str> {
        self.0.get(platform_of(venue)?).map(|(by, _)| by.as_str())
    }

    /// 场所 `venue` 的会话列不列：本机的列，声明了的平台上的列。
    pub(crate) fn lists(&self, venue: &str) -> bool {
        venue == super::LOCAL || self.by(venue).is_some()
    }

    /// 人的头在场所 `venue` 的会话里当谁说话（VL-1 补）：列进来它的包在这个平台上声明的主人；没声明的、没列进来的没有。
    pub(crate) fn operator(&self, venue: &str) -> Option<&ExternalId> {
        self.0.get(platform_of(venue)?)?.1.as_ref()
    }

    /// 列表那一项写不写 `operable`：有 [`Shown::operator`]，会话目录 `dir` 的日志第一条又没关起来（关着的人的头只读得到）。
    /// 只给有主人的平台读一次第一条，别的不碰磁盘。
    pub(crate) fn operable(&self, venue: &str, dir: &Path) -> bool {
        self.operator(venue).is_some()
            && miyu_store::log::first_event(dir).is_ok_and(
                |event| matches!(&event.body, Body::SessionCreated(created) if !created.confined),
            )
    }
}
