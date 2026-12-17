//! 会话列表里列哪些会话（施工 VL-1，`internal/blueprint/venues.md`「会话列表里的场所会话」）：本机的都列；场所会话只列软件包在
//! 清单里声明了 `[connection] sessions` 的平台上的，那一项带 `listed_by`（声明它的包）。核心不认识哪个包：照装着的包的清单现算，
//! 以前造的会话不用迁。`session.list`、订阅的回应、`sessions.changed` 共用这一份；她的 `sessions` 工具、`history` 不用它，照旧只看
//! 本机的。
//!
//! 声明它的包同时声明了这个平台上的主人（`[connection] owner`，VL-1 补）的，人的头能在没关起来的那几个会话里当那个主人说话、
//! 说命令（`venues.rs` 的 `as_owner`），列表那一项另写 `operable: true`；关着的、沙盒开关这一刻关着的也一样（施工 VL-4）；封存了的
//! 不写（施工 VL-5）。
//!
//! 场所会话没有过对话的不列（施工 VL-3，[`Shown::heard`]）。

use std::collections::BTreeMap;

use miyu_kernel::id::ExternalId;
use miyu_store::index::Row;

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

    /// 照日志算出来的一行列不列（施工 VL-3，`venues.md`「会话列表里的场所会话」第 5 条）：本机的列；场所会话要有过对话才列，
    /// 只有造会话那一条和核心自己记的事实的不列。造出来就挂着、没人能在头上删的空会话（例如对方后来写进对应表以前留下的那个
    /// 关着的）不扰人；来了第一句，会话报「变了」，那一次推送就把它推出来。
    ///
    /// 只看索引这一行已经算好的几格，不另读日志：人说过话（`last_spoken`）、有第一句话（`preview`，不是人叫的那一轮也有）、
    /// 调过模型（`tokens`，她说的话都经它）。只照场所前缀挑的那一道（[`Shown::lists`]）在补到日志末尾以前就能挑，这一道
    /// 要补到末尾以后才对：索引的行只在列的时候补。
    pub(crate) fn heard(row: &Row) -> bool {
        heard(
            &row.venue,
            row.last_spoken.is_some(),
            &row.preview,
            row.tokens,
        )
    }

    /// 同 [`Shown::heard`]，照列出来的一项判（会话列表的推送只算那一个会话，手里是它）。`tokens` 要在填连同子孙的以前看。
    pub(crate) fn heard_listed(listed: &super::Listed) -> bool {
        heard(
            &listed.venue,
            listed.last_spoken.is_some(),
            &listed.preview,
            listed.tokens,
        )
    }

    /// 列表那一项写不写 `operable`：有 [`Shown::operator`]，会话又没关起来，或者关着但沙盒开关这一刻关着（施工 VL-4）；封存了的
    /// 不写，什么都发不进（施工 VL-5）。都照索引那一行补到日志末尾的算，不另读日志。
    pub(crate) fn operable(&self, listed: &super::Listed) -> bool {
        !listed.sealed
            && self.operator(&listed.venue).is_some()
            && opened(listed.confined, listed.unsandboxed)
    }
}

/// 人的头碰得到、能当主人操作的会话（施工 VL-4）：没关起来的，或者关着但沙盒开关这一刻关着。平台有没有声明主人调的一方
/// 另看（[`Shown::operator`]）。
pub(crate) fn opened(confined: bool, unsandboxed: bool) -> bool {
    !confined || unsandboxed
}

/// [`Shown::heard`] 的判法：本机的，或者人说过话、有第一句话、调过模型的。
fn heard(venue: &str, spoken: bool, preview: &str, tokens: u64) -> bool {
    venue == super::LOCAL || spoken || !preview.is_empty() || tokens > 0
}
