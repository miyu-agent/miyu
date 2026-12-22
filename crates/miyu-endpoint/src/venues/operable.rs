//! 人的头这一刻能不能当清单声明的主人操作一个场所会话（施工 VL-1 补、VL-4，`internal/blueprint/venues.md`「主人的头在场所会话里」）：
//! 声明列进来它的包在这个平台上声明了主人，会话又没关起来，或者关着但沙盒开关这一刻关着。第 4 道（`sessions/confined.rs` 的
//! `reachable`）和不带 `as` 说话、说命令（`venues.rs` 的 `as_owner`）照同一个判法；列表那一项的 `operable` 照索引那一行算
//! （`list/shown.rs`），同一个判法；删了的在回收处里，开关照它自己那份日志读（`trash.rs` 的 `touches`，施工 TRI-3），也是同一个判法。
//!
//! 开关照会话列表的索引那一行补到日志末尾的读（`list::one`）：会话一批批落盘时那一行跟着往上盖，没载入的会话只读多出来的
//! 一截，不整份读日志。只在关着、平台声明了主人时读。

use miyu_kernel::id::{ExternalId, SessionId};

use crate::Core;
use crate::list::shown::{Shown, opened};

/// 会话 `id`（场所 `venue`，关没关着 `confined`）这一刻人的头当谁操作：平台声明的主人；平台没声明、会话关着而沙盒开关开着
/// 的没有。
pub(crate) async fn operator(
    core: &Core,
    id: &SessionId,
    venue: &str,
    confined: bool,
) -> Option<ExternalId> {
    let owner = Shown::of(core).operator(venue)?.clone();
    let unsandboxed = confined && switched_off(core, id).await;
    opened(confined, unsandboxed).then_some(owner)
}

/// 会话 `id` 的沙盒开关这一刻关着：照索引那一行补到日志末尾的。读不出来的（删了、日志坏了）当开着。
async fn switched_off(core: &Core, id: &SessionId) -> bool {
    let (root, index, id) = (core.root.clone(), core.index(), id.clone());
    tokio::task::spawn_blocking(move || {
        crate::list::one(&root, &index, &id, false).is_some_and(|listed| listed.unsandboxed)
    })
    .await
    .unwrap_or(false)
}
