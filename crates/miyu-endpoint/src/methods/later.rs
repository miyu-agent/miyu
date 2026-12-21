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
/// 对上。`command.run` 的照命令表问（[`commands::answered_later`]），别的命令照旧按顺序答。施工 CB-1 补全了要连网、碰大量
/// 磁盘、等补索引的；照顺序答的每个方法登记在同一个目录的 `pace.toml` 里、写明为什么快，门禁查两边至少有一处。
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
        "package.remove" | "package.reset" | "package.upgrade" => true,
        // 施工 CB-1：要连网、碰大量磁盘的。软件源的索引超过 24 小时要先拿（看包的详情、搜、盘点升级）；查包要一个个比哈希，
        // 清缓存要和装包同一把锁；模型目录头一回最多等 20 秒，`model.list` 带 `refresh` 的挨家拉列表，试一家要真发一句；额度最多等 10 秒；
        // 回顾要叫一次模型；算向量每条最多等 30 秒；查驱动的编码要重启那个扩展；查用量先补没记进去的日志、缺的汇率最多等 2 秒。
        "package.info" | "package.search" | "package.sync" | "package.upgrades"
        | "package.check" | "package.clean" | "model.list" | "model.embed" | "provider.detect"
        | "provider.catalog" | "provider.test" | "session.quota" | "session.recap"
        | "driver.check" | "usage.query" | "usage.convert" => true,
        // 施工 CB-1：MCP 服务的浏览器登录要先找授权服务器、动态注册，贴回来的地址要换令牌，都要连外面。
        "mcp.login" | "mcp.login_finish" => true,
        // 施工 CB-1：导出、导入会话要读写整个会话连同后代的日志和附件，大的几秒以上。
        "session.export" | "session.import" => true,
        // 施工 TRI-2：列回收处要整份读删了的会话的日志，真删、清空要照整份日志留用量的底、删很多文件。恢复只改名，照顺序答。
        "trash.list" | "trash.purge" | "trash.clear" => true,
        // 施工 CB-1：知识库要补索引、等补索引的（上万篇要几分钟）：重建、挂目录当场补完；删库要等这个库后台那一趟补完；读 PDF、
        // 网页要拉起抽字的小程序。列库、列文档、搜带 `wait: true` 的补完再回，不带的不等补、照顺序答（施工 K-11、KB-1）。
        "kb.reindex" | "kb.mount" | "kb.delete" | "kb.read" => true,
        "kb.list" | "kb.documents" | "kb.search" => {
            request.params.get("wait").and_then(Value::as_bool) == Some(true)
        }
        _ => false,
    }
}

/// [`answered_later`] 认的请求里，连接断了也要办完的（施工 PK-9）：装、卸、升级软件包。网页刷新、断网时砍在下载、解包的
/// 中途会留下装了一半的目录、半截的本地库记录；办完了回应发不出去就丢掉。
pub(crate) fn outlives_connection(request: &Request) -> bool {
    OUTLIVING.contains(&request.method.as_str())
}

/// 装卸软件包这几种（[`outlives_connection`]）。
const OUTLIVING: [&str; 4] = [
    "package.install",
    "package.remove",
    "package.reset",
    "package.upgrade",
];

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
        "package.install" | "package.remove" | "package.reset" | "package.upgrade"
        | "package.info" | "package.search" | "package.sync" | "package.upgrades"
        | "package.check" | "package.clean" | "mcp.login" | "mcp.login_finish" => {
            crate::packages::methods::call(core, peer, caller, request).await
        }
        "model.list" => models::list(core, peer.language, params(request)?).await,
        "model.embed" => crate::embedding::embed(core, params(request)?).await,
        "provider.detect" => crate::providers::detect(core).await,
        "provider.catalog" => crate::providers::catalog(core, peer, params(request)?).await,
        "provider.test" => crate::providers::test(core, peer, params(request)?).await,
        "session.quota" => crate::quota::quota(core, peer, params(request)?).await,
        "session.recap" => super::session::recap(core, request).await,
        "session.export" => crate::export::export(core, peer, params(request)?).await,
        "session.import" => crate::import::import(core, params(request)?).await,
        "trash.list" | "trash.purge" | "trash.clear" => crate::trash::call(core, request).await,
        "usage.query" => crate::usage::query(core, peer.language, params(request)?).await,
        "usage.convert" => crate::usage::convert::convert(core, params(request)?).await,
        // 查扩展驱动的编码稳不稳（施工 MD-3）：会重启那个扩展。
        "driver.check" => models::check::check(core, peer, params(request)?).await,
        method if method.starts_with("kb.") => {
            crate::knowledge::call(core, method, &request.params).await
        }
        _ => Err(Refusal::UNKNOWN_METHOD),
    }
}

#[cfg(test)]
mod tests;
