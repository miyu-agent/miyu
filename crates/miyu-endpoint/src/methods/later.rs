//! 在后台答的请求（施工 8-20 补、R-7 补、V-6 上）：哪些在后台答、怎么办。

use std::sync::Arc;

use serde_json::Value;

use super::params;
use crate::hello::{Caller, Peer};
use crate::refusal::Refusal;
use crate::wire::Request;
use crate::{Core, backstage, commands, files, job_output, memory, models};

/// 在后台答的自带请求（施工 8-20 补，`protocol.md`「一个连接」第 1 条）：`model.call` 要等模型说完，几秒到几分钟；现在就整理
/// 记忆（`memory.dream`，`command.run` 的 `/dream`，施工 R-7 补）几秒到十几秒。同一个连接后面的请求不等它，回应照 `id`
/// 对上。`command.run` 的照命令表问（[`commands::answered_later`]），别的命令照旧按顺序答。
pub(crate) fn answered_later(core: &Core, request: &Request) -> bool {
    match request.method.as_str() {
        // 停子代理要等它停下、回报落了盘（连它派的一起，几秒），一下子停上百个的不能排成一队（施工 7-4 修，网页 10-26 报）。
        "model.call" | "memory.dream" | "package.call" | "bus.call" | "job.stop" => true,
        "command.run" => commands::answered_later(core, request),
        // 要等的在后台答（施工 V-6 上）：清单建完、输出长了才回，不挡这个连接别的请求。
        "fs.find" | "job.output" | "shell.output" => {
            request.params.get("wait").and_then(Value::as_bool) == Some(true)
        }
        // 装、卸、升级软件包（施工 PK-9）：从软件源下载、解包要几秒到几分钟，原来同一个连接后面的请求（网页点开别的包看详情、
        // 发消息）都等它装完。看一眼（`preview`）很快，照旧按顺序答。几个装包之间照旧由 `Core::packaging` 排队。
        "package.install" => request.params.get("preview").and_then(Value::as_bool) != Some(true),
        "package.remove" | "package.upgrade" => true,
        _ => false,
    }
}

/// [`answered_later`] 认的请求里，连接断了也要办完的（施工 PK-9）：装、卸、升级软件包。网页刷新、断网时砍在下载、解包的
/// 中途会留下装了一半的目录、半截的本地库记录；办完了回应发不出去就丢掉。
pub(crate) fn outlives_connection(request: &Request) -> bool {
    OUTLIVING.contains(&request.method.as_str())
}

/// 装卸软件包这几种（[`outlives_connection`]）。
const OUTLIVING: [&str; 3] = ["package.install", "package.remove", "package.upgrade"];

/// 把一条在后台答的请求交出去：一般的进这个连接的任务组，连接断了一起停；`outlives` 的（[`outlives_connection`]）单独起，
/// 连接断了 `abort_all` 砍不到它，办完为止。
pub(crate) fn hand_off(
    background: &mut tokio::task::JoinSet<()>,
    outlives: bool,
    task: impl std::future::Future<Output = ()> + Send + 'static,
) {
    if outlives {
        tokio::spawn(task);
    } else {
        background.spawn(task);
    }
}

/// 在后台办一条 [`answered_later`] 认的请求，连接的这一头是 `peer`（`command.run` 的回执照它的语言写），连接是谁是 `caller`：
/// 它的包是核心拉起的扩展的（施工 X-18：`package.call` 照它查能调哪几个，人的连接没有）。
pub(crate) async fn call_later(
    core: &Arc<Core>,
    peer: Peer,
    caller: &Caller,
    request: &Request,
) -> Result<Value, Refusal> {
    match request.method.as_str() {
        "model.call" => models::call(core, caller.package.as_deref(), params(request)?).await,
        "memory.dream" => memory::dream::call(core, &request.params).await,
        // 转给扩展时带上调的这一头这一刻的界面语言（施工 ML-1）。
        "package.call" => backstage::call(core, (caller, peer.language), params(request)?).await,
        "bus.call" => backstage::bus::call(core, (caller, peer.language), params(request)?).await,
        "command.run" => {
            let params = commands::spoken(params(request)?, caller);
            commands::run(core, &peer, &request.id, params).await
        }
        "fs.find" => files::find(core, params(request)?).await,
        "job.output" => job_output::read(core, params(request)?).await,
        "shell.output" => crate::shell_output::read(core, params(request)?).await,
        "job.stop" => super::session::stop_job(core, request).await,
        "package.install" | "package.remove" | "package.upgrade" => {
            crate::packages::methods::call(core, peer, caller, request).await
        }
        _ => Err(Refusal::UNKNOWN_METHOD),
    }
}

#[cfg(test)]
mod tests;
