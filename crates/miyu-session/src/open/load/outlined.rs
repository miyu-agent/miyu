//! 以前造的会话载入时补上混合压缩（施工 CT-5，`internal/blueprint/compaction.md` 第十六条第 8 条）：快照里没有它的字和数的，这里
//! 先补在内存里，载入以后头一下就手动压缩的也照它。下一个回合开始时记成换快照（`actor/model/line.rs`）。

use miyu_kernel::event::SessionCreated;
use miyu_kernel::session::Policy;
use miyu_policy::Snapshot;
use miyu_store::resources::ResourceRoot;

use super::LoadError;
use crate::TARGET;

/// 补好的快照、照它造的策略，和补没补。冻住的（fork 子代理：一直用父会话那一份）不补；字读不了的照旧，记一行。
pub(super) fn outlined(
    (snapshot, policy): (Snapshot, Policy),
    created: &SessionCreated,
    resources: &ResourceRoot,
) -> Result<((Snapshot, Policy), bool), LoadError> {
    if !snapshot.lacks_outline() || crate::memory::fork_child(created) {
        return Ok(((snapshot, policy), false));
    }
    match resources.outline_texts() {
        Ok(texts) => {
            let snapshot = snapshot.with_outline(texts);
            let policy = snapshot.policy().map_err(LoadError::Policy)?;
            Ok(((snapshot, policy), true))
        }
        Err(error) => {
            tracing::warn!(target: TARGET, error = %error, "outline texts not read");
            Ok(((snapshot, policy), false))
        }
    }
}
