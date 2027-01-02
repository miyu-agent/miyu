//! 扩展的方法（施工 9-4 上，`internal/blueprint/extensions.md`「对外的样子」）：`extension.status` 列起来时读到的 `process` 包，
//! `extension.enable`、`extension.disable` 先写开关再动进程，`extension.restart` 请它退出、重新拉起；`extension.stop`、
//! `extension.start` 只停、只起进程，不动开关（施工 EX-9：停用和停进程是两回事）。开、关、重启、停、起一件件办。扩展
//! 自己调不了（`connection.rs` 先拒）。要的能力还有没批的，`enable` 要带上 `approve` 批、`restart`、`start` 拒绝（施工 9-4 下上，
//! `approval.rs`）。

use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use miyu_config::package::{Manifest, PackageKind};
use miyu_store::extensions::{self as file, Switches};

use super::approval::{self, needs_approval};
use super::{Reason, State, TARGET, on, processes, read_switches, stderr, switches_path};
use crate::Core;
use crate::hello::Peer;
use crate::methods::params;
use crate::personas::pick;
use crate::refusal::Refusal;
use crate::wire::Request;

/// `disable`、`restart`、`stop`、`start` 的参数。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageParams {
    /// 包的编号。
    package: String,
}

/// `enable` 的参数（施工 9-4 下上）：多一个 `approve`，这一下批哪几个能力。
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EnableParams {
    /// 包的编号。
    package: String,
    /// 批的能力的名字：可以不写。
    #[serde(default)]
    approve: Option<Vec<String>>,
}

/// 分发 `extension.*`（施工 EX-9 从 `methods.rs` 挪过来：那边到了行数上限）。
pub(crate) async fn call(
    core: &Arc<Core>,
    peer: Peer,
    request: &Request,
) -> Result<Value, Refusal> {
    match request.method.as_str() {
        "extension.status" => Ok(status(core, peer)),
        "extension.enable" => enable(core, peer, params(request)?).await,
        "extension.disable" => disable(core, peer, params(request)?).await,
        "extension.restart" => restart(core, peer, params(request)?).await,
        "extension.stop" => stop(core, peer, params(request)?).await,
        "extension.start" => start(core, peer, params(request)?).await,
        _ => Err(Refusal::UNKNOWN_METHOD),
    }
}

/// `extension.status`：起来时读到的 `process` 包，照编号排。订阅扩展的推送时的回应也是它（施工 9-4 补）。
pub(crate) fn status(core: &Core, peer: Peer) -> Value {
    let (switches, _) = read_switches(core);
    let packages = core.system_packages();
    let listed: Vec<Value> = processes(&packages)
        .map(|(id, manifest)| one(core, id, manifest, &switches, peer))
        .collect();
    json!({ "extensions": listed })
}

/// 包 `id` 这时的一项（施工 9-4 补，`extension.changed` 推的就是它）：不是起来时读到的 `process` 包的没有。
pub(crate) fn entry(core: &Core, id: &str, peer: Peer) -> Option<Value> {
    let manifest = &extension(core, id).ok()?;
    let (switches, _) = read_switches(core);
    Some(one(core, id, manifest, &switches, peer))
}

/// `extension.enable`：要的能力还有没批的，照 `approve` 批（施工 9-4 下上）；批过的、开着的一起记下，照登记缓存先登记
/// 它的工具（施工 O-2 中），没在跑的拉起。
///
/// 开包只有一条路（施工 UX-1修）：只认扩展，照 `package.enable` 的那一条开（[`crate::packages::switch::switch_on`]），回应照旧是
/// 扩展的这一项。
pub(crate) async fn enable(
    core: &Arc<Core>,
    peer: Peer,
    params: EnableParams,
) -> Result<Value, Refusal> {
    let id = params.package.as_str();
    extension(core, id)?;
    crate::packages::switch::switch_on(core, peer, id, params.approve.as_deref()).await?;
    entry(core, id, peer).ok_or(Refusal::UNKNOWN_PACKAGE)
}

/// 打开扩展 `id` 的进程那一截：只由开包的那一条路调（[`crate::packages::switch::switch_on`]，施工 UX-1修），别处不直接调。
/// 程序不在的拒绝 `program_missing`，开了也起不来（`package-pages.md`「程序不在就当没装」）。
pub(crate) async fn turn_on(
    core: &Arc<Core>,
    peer: Peer,
    id: &str,
    approve: Option<&[String]>,
) -> Result<Value, Refusal> {
    let manifest = &extension(core, id)?;
    if crate::packages::program_missing(core, id, manifest) {
        return Err(Refusal::PROGRAM_MISSING);
    }
    let _one_at_a_time = core.extensions.ops.lock().await;
    let (mut switches, version) = read_switches(core);
    approval::approve(core, (id, manifest), approve, &mut switches)?;
    switches.on.insert(id.to_string(), true);
    write(core, id, &switches, version.as_deref())?;
    // 开也会抹掉这次运行里叫停的记号（施工 EX-9）。
    core.extensions.stops.clear(id);
    core.launch_discovering(id, manifest);
    // 它带的 MCP 服务跟着起（施工 X-3 下）。
    core.start_services(id, manifest);
    core.extensions.notify(id);
    Ok(one(core, id, manifest, &switches, peer))
}

/// `extension.disable`：记成关着，在跑的请它退出、等它退出，它的工具出目录（施工 O-2 中）。
///
/// 关包只有一条路（施工 UX-1修，同 [`enable`]）。
pub(crate) async fn disable(
    core: &Arc<Core>,
    peer: Peer,
    params: PackageParams,
) -> Result<Value, Refusal> {
    let id = params.package.as_str();
    extension(core, id)?;
    crate::packages::switch::switch_off(core, peer, id).await?;
    entry(core, id, peer).ok_or(Refusal::UNKNOWN_PACKAGE)
}

/// 关掉扩展 `id` 的进程那一截：只由关包的那一条路调（[`crate::packages::switch::switch_off`]，施工 UX-1修）。
pub(crate) async fn turn_off(core: &Arc<Core>, peer: Peer, id: &str) -> Result<Value, Refusal> {
    let manifest = &extension(core, id)?;
    let _one_at_a_time = core.extensions.ops.lock().await;
    let (mut switches, version) = read_switches(core);
    switches.on.insert(id.to_string(), false);
    write(core, id, &switches, version.as_deref())?;
    // 停用盖过叫停：状态是关着，再开照常拉起（施工 EX-9）。
    core.extensions.stops.clear(id);
    core.extensions.halt(id).await;
    crate::provide::withdraw(core, id);
    // 它带的 MCP 服务跟着停、工具出目录（施工 X-3 下）。
    core.stop_services(id, manifest).await;
    core.extensions.notify(id);
    Ok(one(core, id, manifest, &switches, peer))
}

/// `extension.restart`：请它退出、等它退出，重新拉起，连续失败从零数。关着的拒绝；要的能力还有没批的拒绝
/// `needs_approval`（批走 `enable`，施工 9-4 下上）。
pub(crate) async fn restart(
    core: &Arc<Core>,
    peer: Peer,
    params: PackageParams,
) -> Result<Value, Refusal> {
    restart_process(core, peer, &params.package).await
}

/// 重启扩展 `id` 的进程（`extension.restart`；施工 X-4 起 `package.restart` 也走这里，它另外重启带的 MCP 服务）。叫停了的照样
/// 拉起，记号抹掉（施工 EX-9，同 `systemctl restart`）。
pub(crate) async fn restart_process(
    core: &Arc<Core>,
    peer: Peer,
    id: &str,
) -> Result<Value, Refusal> {
    let manifest = &extension(core, id)?;
    let _one_at_a_time = core.extensions.ops.lock().await;
    let switches = startable(core, id, manifest)?;
    core.extensions.halt(id).await;
    core.launch(id, manifest);
    Ok(one(core, id, manifest, &switches, peer))
}

/// `extension.stop`（施工 EX-9）：请它退出、等它退出，这次运行里不再拉起（崩溃重启、装卸升级以后照开关拉起的都不拉），记成停下
/// `requested`。开关、工具、带的 MCP 服务都不动。停用着的什么都不做，照样回那一项；停着的再停照收。
pub(crate) async fn stop(
    core: &Arc<Core>,
    peer: Peer,
    params: PackageParams,
) -> Result<Value, Refusal> {
    let id = params.package.as_str();
    let manifest = &extension(core, id)?;
    let _one_at_a_time = core.extensions.ops.lock().await;
    let (switches, _) = read_switches(core);
    if on(&switches, id, manifest) {
        core.extensions.stops.mark(id);
        core.extensions.halt(id).await;
        core.extensions.hold(id, Reason::Requested);
    }
    Ok(one(core, id, manifest, &switches, peer))
}

/// `extension.start`（施工 EX-9）：抹掉叫停的记号、拉起；在跑的、在等着再拉起的不动。停用着的拒绝 `extension_off`，要的能力还有
/// 没批的拒绝 `needs_approval`（同 `restart`）。
pub(crate) async fn start(
    core: &Arc<Core>,
    peer: Peer,
    params: PackageParams,
) -> Result<Value, Refusal> {
    let id = params.package.as_str();
    let manifest = &extension(core, id)?;
    let _one_at_a_time = core.extensions.ops.lock().await;
    let switches = startable(core, id, manifest)?;
    core.launch(id, manifest);
    Ok(one(core, id, manifest, &switches, peer))
}

/// 人要拉起扩展 `id`（`restart`、`start`）以前查一遍：停用着的拒绝 `extension_off`，要的能力还有没批的拒绝 `needs_approval`；
/// 都过了抹掉叫停的记号（施工 EX-9），交回读到的开关。
fn startable(core: &Core, id: &str, manifest: &Manifest) -> Result<Switches, Refusal> {
    let (switches, _) = read_switches(core);
    if !on(&switches, id, manifest) {
        return Err(Refusal::extension_off(id));
    }
    let left = approval::unapproved(core, id, manifest);
    if !left.is_empty() {
        return Err(needs_approval(&left));
    }
    core.extensions.stops.clear(id);
    Ok(switches)
}

/// 编号是 `id` 的 `process` 包的清单：没有、读不成的 `unknown_package`，是界面的 `not_an_extension`。
fn extension(core: &Core, id: &str) -> Result<Manifest, Refusal> {
    let manifest = core
        .system_packages()
        .iter()
        .find(|found| found.id == id)
        .and_then(|found| found.read.as_ref().ok())
        .cloned()
        .ok_or(Refusal::UNKNOWN_PACKAGE)?;
    match manifest.kind {
        PackageKind::Process => Ok(manifest),
        PackageKind::Ui
        | PackageKind::Builtin
        | PackageKind::Worker
        | PackageKind::Mascot
        | PackageKind::Theme
        | PackageKind::Bundle => Err(Refusal::NOT_AN_EXTENSION),
    }
}

/// 把改过的开关（开、关、批过的能力）整份写回：写不进的拒绝（`internal_error`），进程不动。`version` 是读的时候的版本。
pub(crate) fn write(
    core: &Core,
    id: &str,
    switches: &Switches,
    version: Option<&str>,
) -> Result<(), Refusal> {
    file::write(&switches_path(core), switches, version).map_err(|error| {
        tracing::error!(target: TARGET, package = id, error = %error, "extension switch not written");
        Refusal::INTERNAL
    })
}

/// 没有程序、服务的包的开关（施工 UX-1 补）：记成 `on`，推一次「谁变了」。同扩展的开关一件件办。
pub(crate) async fn set_on(core: &Core, id: &str, on: bool) -> Result<(), Refusal> {
    let _one_at_a_time = core.extensions.one_at_a_time().await;
    let (mut switches, version) = read_switches(core);
    switches.on.insert(id.to_string(), on);
    write(core, id, &switches, version.as_deref())?;
    core.extensions.notify(id);
    Ok(())
}

/// 一个扩展：编号、名字（照连接的语言挑）、`start`、开没开、这时的状态；声明了能力的多 `capabilities`，还有没批的多
/// `unapproved`（施工 9-4 下上）。开没开、批过哪些照 `switches`。
fn one(core: &Core, id: &str, manifest: &Manifest, switches: &Switches, peer: Peer) -> Value {
    let on = super::on(switches, id, manifest);
    let status = core.extensions.status(id);
    let start = manifest
        .process
        .as_ref()
        .map_or("manual", |process| process.start.as_str());
    let mut item = json!({
        "package": id,
        "name": pick(&manifest.name, peer.language),
        "start": start,
        "on": on,
        "state": status.state.as_str(),
        "failures": status.failures,
    });
    details(&mut item, status.state, &stderr::path(core, id));
    if let Some((listed, left)) = approval::shown(core, id, manifest, peer.language) {
        item["capabilities"] = listed;
        if let Some(left) = left {
            item["unapproved"] = left;
        }
    }
    item
}

/// 一个进程这时的细节（施工 X-4 从 `one` 挪出来，软件包列表上的 MCP 服务也用）：在跑的带 `pid`（网址的 MCP 服务没有，施工 X-32 上），在等的带 `retry_in`（还差几毫秒），
/// 停下的带 `reason` 和标准错误 `stderr_file` 的最后几行 `stderr`；人叫停的（施工 EX-9）不带 `stderr`：不是出了错。
pub(crate) fn details(item: &mut Value, state: State, stderr_file: &Path) {
    match state {
        State::Starting { pid: Some(pid) } | State::Running { pid: Some(pid) } => {
            item["pid"] = json!(pid)
        }
        State::Waiting { until } => {
            let left = until.saturating_duration_since(tokio::time::Instant::now());
            item["retry_in"] = json!(u64::try_from(left.as_millis()).unwrap_or(u64::MAX));
        }
        State::Stopped(reason) => {
            item["reason"] = json!(reason.as_str());
            if reason != Reason::Requested
                && let Some(tail) = stderr::tail(stderr_file)
            {
                item["stderr"] = json!(tail);
            }
        }
        State::Starting { pid: None }
        | State::Running { pid: None }
        | State::Off
        | State::Dormant => {}
    }
}
