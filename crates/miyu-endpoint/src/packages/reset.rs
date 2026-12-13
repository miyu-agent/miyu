//! 恢复出厂版（施工 IR-2，设计 `74-组件独立发版.md` IR3）：`package.reset {"package": "<编号>"}` 移除 `home` 层的受管覆盖
//! 副本与本地库记录，让下层的出厂包重新生效；保留全部用户配置（`etc/`）、状态（`var/lib/`）和扩展开关，不碰出厂文件。

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;

use miyu_store::packages::{Layer, install, local};

use super::manage::{blocking, home, leaving, refs};
use super::{TARGET, listed, packages};
use crate::Core;
use crate::config::methods::words;
use crate::hello::Peer;
use crate::refusal::Refusal;

/// `package.reset` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResetParams {
    /// 要恢复出厂版的软件包编号。
    package: String,
}

/// `package.reset`：移除 `home` 层的受管覆盖副本并重读，回现在生效的那一份软件包信息。
pub(crate) async fn reset(
    core: &Arc<Core>,
    peer: Peer,
    params: ResetParams,
) -> Result<Value, Refusal> {
    if !miyu_store::personas::valid(&params.package) {
        return Err(Refusal::BAD_PARAMS);
    }
    let _one_at_a_time = core.packaging.lock().await;
    let places = packages(core);
    let home_dir = home(core)?;
    let local_root = places.local_root();
    let id = params.package;
    let check_root = local_root.clone();
    let check_id = id.clone();
    let managed = blocking(move || {
        Ok(local::desc(&check_root, &check_id).is_some_and(|desc| desc.managed_overlay))
    })
    .await?;
    if !managed {
        return Err(Refusal::NOT_MANAGED_OVERLAY);
    }
    let before = core.system_packages();
    if !before
        .iter()
        .any(|one| one.id == id && one.layer != Layer::Home)
    {
        return Err(Refusal::NOT_MANAGED_OVERLAY);
    }
    let all = refs(&before);
    let without = leaving(&all, &id);
    core.switch_packages(&all, &without).await;
    let remove_id = id.clone();
    let remove_root = local_root.clone();
    if let Err(refusal) = blocking(move || {
        install::take_out(&home_dir, &remove_id)?;
        super::local::forget(&remove_root, &remove_id);
        Ok(())
    })
    .await
    {
        core.switch_packages(&without, &all).await;
        return Err(refusal);
    }
    core.reload_packages();
    let now = core.system_packages();
    core.switch_packages(&without, &refs(&now)).await;
    tracing::info!(target: TARGET, package = id.as_str(), "package reset to shipped");
    let words = words(core, peer.language)?;
    let active = now
        .iter()
        .find(|one| one.id == id)
        .ok_or(Refusal::UNKNOWN_PACKAGE)?;
    Ok(listed(
        core,
        active,
        (&places, &now),
        &words,
        peer.language,
        false,
    ))
}
