//! 预设列表里每个预设带的 token 数（施工 DM-4，2026-11-09 发版前检查第 4 条：新建会话时头在右下角写选的预设占多少）：新会话
//! 照它开、不算人格的那几块，即 system 里人设、场所、群聊以外的，加上工具的说明和参数格式。照不写会话、无人格的
//! `session.context` 那一份备、估（同一个本地估算器），只备不造。
//!
//! 每次列都现算，不存：release 下备、估一个预设 1～2 ms（2026-11-09 在出厂的基础系统上量），存了反倒要管配置、装的包、
//! 工具架子换代以后作废。备的时候要的给模型看的字照资源目录的架子取（施工 PERF-5，`miyu_store` 的 `resources/texts.rs`）：
//! 文件没变的不再读，改了的下一次就是新的。
//!
//! 不等模型、等不久（施工 PR-12，2026-12-02 主人在 Windows 上报预设框一直「正在加载」）：估法只看字，用不着模型，备的时候
//! 不接模型、不等模型目录读完（`miyu_session::preview_parts`）；一个列表里的全部估加起来最多等 [`WAIT`]，没估完的不带。
//! 列预设在连接上按顺序答，原来哪一步等不到，列表和这个连接后面的请求就一起等下去。

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use miyu_kernel::session::Said;
use miyu_session::{Context, SystemPart};

use crate::Core;
use crate::hello::Peer;
use crate::session_tools::new_session;

use super::TARGET;

/// 一个列表里估 token 最多等多久：平常几个预设加起来几毫秒到几十毫秒，等到这么久的是哪一步卡住了。
const WAIT: Duration = Duration::from_secs(1);

/// `ids` 这几个预设的 token 数，照列的先后一个个估：备不出来的没有；过了 [`WAIT`] 还没估完的也没有，记一行。
pub(super) async fn of_all(core: &Arc<Core>, peer: Peer, ids: &[String]) -> BTreeMap<String, u64> {
    within(WAIT, ids, |id| of(core, peer, id)).await
}

/// 照 `estimate` 一个个估 `ids`，一共最多等 `wait`：到点的交回已经估好的，没估完的那一个连同后面的不带。
async fn within<'a, F, Fut>(wait: Duration, ids: &'a [String], estimate: F) -> BTreeMap<String, u64>
where
    F: Fn(&'a str) -> Fut,
    Fut: Future<Output = Option<u64>>,
{
    let mut counted = BTreeMap::new();
    let all = async {
        for id in ids {
            if let Some(tokens) = estimate(id).await {
                counted.insert(id.clone(), tokens);
            }
        }
    };
    if tokio::time::timeout(wait, all).await.is_err() {
        tracing::warn!(
            target: TARGET,
            counted = counted.len(),
            total = ids.len(),
            "preset tokens late"
        );
    }
    counted
}

/// 预设 `preset` 的 token 数：备不出来的没有。
async fn of(core: &Arc<Core>, peer: Peer, preset: &str) -> Option<u64> {
    let mut setup = new_session(core, peer, Some(None), Some(preset.to_string()))
        .await
        .ok()?;
    let context = miyu_session::preview_parts(setup.create(core)).await.ok()?;
    Some(fixed(&context))
}

/// 不随人格、场所变的：system 去掉人设、场所说明、群聊格式，加上工具，再加上第一轮开头核心自己带的常量事实（施工 SF-1：原来
/// 在 system 里的核心的几行、几段说明，预估照 `miyu_session::preview_parts` 交的算）。
fn fixed(context: &Context) -> u64 {
    let system: u64 = context
        .system
        .iter()
        .filter(|(part, _)| {
            !matches!(
                part,
                SystemPart::Persona | SystemPart::Venue | SystemPart::Group
            )
        })
        .map(|(_, tokens)| tokens)
        .sum();
    let tools: u64 = context
        .breakdown
        .tools
        .iter()
        .map(|(_, tokens)| tokens)
        .sum();
    let facts: u64 = context
        .breakdown
        .said
        .iter()
        .filter(|(said, _)| matches!(said, Said::Fact { module: None, .. }))
        .map(|(_, tokens)| tokens)
        .sum();
    system.saturating_add(tools).saturating_add(facts)
}

#[cfg(test)]
mod tests;
