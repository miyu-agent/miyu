//! `package.install`、`package.remove` 照参数分（施工 F-5 上；施工 U23 下上从 `manage.rs` 挪出来）：包文件、包文件夹、装回出厂的、
//! 看一眼。

use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;

use super::approve::{Approve, Arrival};
use super::archive::Then;
use crate::Core;
use crate::hello::Peer;
use crate::refusal::Refusal;
use crate::reverse::Peer as Reverse;

/// `package.install` 的参数：从一份清单装（`path`），或者把卸掉的出厂的包装回来（`package`），二者写一个。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InstallParams {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    package: Option<String>,
    /// 只看一眼、什么都不动（施工 F-8 下补，`preview.rs`）。
    #[serde(default)]
    preview: bool,
    /// 装的时候就批的能力（施工 PK-3 上，`approve.rs`）：编号到能力名。装回出厂的不用批，写了也不理。
    #[serde(default)]
    approve: Option<Approve>,
}

/// `package.remove` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoveParams {
    package: String,
    /// 只看一眼、什么都不动（施工 F-8 下补）。
    #[serde(default)]
    preview: bool,
    /// 连配置目录 `etc/<编号>/`、配置里它的设置项一起删（施工 PK-5、PK-5补，照 pacman 的 `-Rn`）；不写的留下，重装同编号照旧
    /// 用。没装、还留着这几样的编号也收（只删留下的）。
    #[serde(default)]
    purge: bool,
}

/// `package.install`。从包文件、包文件夹真装的，核对、装之前各推一次 `package.progress` 给发起的连接 `caller`（施工 IN-3）；
/// 她的工具经端口装的没有连接。
pub(crate) async fn install(
    core: &Arc<Core>,
    peer: Peer,
    caller: Option<&Reverse>,
    params: InstallParams,
) -> Result<Value, Refusal> {
    super::approve::valid(params.approve.as_ref())?;
    let _one_at_a_time = core.packaging.lock().await;
    // 本机文件夹、包文件装的没有来路（施工 PK-3 上）：前面批过的不接着用。
    let arrival = Arrival {
        approve: params.approve.as_ref(),
        came: None,
        managed_overlay: false,
    };
    match (params.path, params.package, params.preview) {
        (Some(path), None, preview) => {
            let path = Path::new(&path);
            match (super::archive::is_package_file(path), preview) {
                (true, _) => {
                    let then = match preview {
                        true => Then::Preview,
                        false => Then::Install(arrival),
                    };
                    super::archive::install(core, peer, path, (then, None), caller).await
                }
                (false, true) => super::preview::installing(core, peer, path).await,
                (false, false) => {
                    super::manage::from_path(core, (peer, caller), path, (None, arrival)).await
                }
            }
        }
        (None, Some(id), preview) => match preview {
            true => super::preview::restoring(core, peer, &id).await,
            false => super::manage::bring_back(core, peer, &id).await,
        },
        _ => Err(Refusal::BAD_PARAMS),
    }
}

/// `package.remove`：装上的删掉，出厂的记一笔，被依赖着的拒绝；配置目录、配置里它的设置项照 `purge` 留下或删掉（施工 PK-5、
/// PK-5补）。没装的带 `purge` 的只删留下的那几样。
pub(crate) async fn remove(core: &Arc<Core>, params: RemoveParams) -> Result<Value, Refusal> {
    // 没装、带了 `purge` 的：只删它留下的（施工 PK-5补）。
    let installed = core
        .system_packages()
        .iter()
        .any(|one| one.id == params.package);
    if params.purge && !installed {
        return super::settings_left::purge(core, &params.package, params.preview).await;
    }
    if params.preview {
        let _one_at_a_time = core.packaging.lock().await;
        return super::preview::removing(core, &params.package, params.purge).await;
    }
    super::manage::remove_package(core, params.package, params.purge).await
}
