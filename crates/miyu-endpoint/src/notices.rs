//! 给人的通知（施工 J-3 下起，设计 `45-定时和循环.md` 第三节第 2 条、第五节第 3 条；施工 VL-1 从唤醒表挪出来，
//! `internal/blueprint/schedules.md` 第七节、`extensions.md`「给人的通知」）：`notices` 流，头照它弹系统通知。订阅着 `notices`
//! 的连接都推（`subscriptions/listed.rs`，同知识库的进度）。不存盘：没订着的连接收不到，重连也不补。
//!
//! - `schedule.ran {schedule, session, ok}`、`schedules.reset {}`：唤醒表推的（`schedules/ran.rs`、`schedules.rs`）。广播的就是
//!   推送的那一行，照原样转。
//! - `package {package, title, text}`（施工 VL-1）：扩展经 `notice.post` 发的（`post.rs`）。广播的是「`package` 换行 JSON」，
//!   转发时照这个连接这一刻的语言换成字（[`line()`]，同 `backstage::mine` 照包挑的做法）。
//!
//! 同一条流另推 `notices.claimed {claimed}`（施工 TR-1，`viewing.rs`）：有没有连接认领了发后台通知变了。

mod post;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::broadcast;

use miyu_kernel::event::Said;
use miyu_kernel::time::Timestamp;
use miyu_store::human::Human;

use crate::Core;

pub(crate) use post::post;

/// 广播里最多攒几条没收的：到点的一次跑完几个。
const PUSHES: usize = 64;

/// 同一个包的同一句通知至少隔多久才再推（施工 VL-1，项目主人 2026-12-11 定 10 分钟）：额度用完这类，扩展每一次失败都会想说，
/// 人只要知道一次。
const EVERY_MS: i64 = 10 * 60 * 1000;

/// 包的通知在广播里的开头：后面跟着 [`Posted`] 的 JSON。写好的推送行以 `{` 开头，分得开。
const PACKAGE: &str = "package\n";

/// 通知的广播，和包的通知上一次推的时刻。克隆的是同一个。
#[derive(Debug, Clone)]
pub(crate) struct Notices {
    pushes: broadcast::Sender<String>,
    /// （包，那一句的编号）→ 上一次推的时刻（Unix 毫秒）：照它限流。句子只能是包自己 `human/en.json` 里有的，条数有数。
    posted: Arc<Mutex<BTreeMap<(String, String), i64>>>,
}

impl Default for Notices {
    fn default() -> Notices {
        Notices {
            pushes: broadcast::channel(PUSHES).0,
            posted: Arc::default(),
        }
    }
}

/// 一条包的通知在广播里的样子：还没换成字，转发时照每个连接的语言换。
#[derive(Debug, Serialize, Deserialize)]
struct Posted {
    package: String,
    said: Said,
    at: Timestamp,
}

impl Notices {
    /// 收通知的一头。
    pub(crate) fn subscribe(&self) -> broadcast::Receiver<String> {
        self.pushes.subscribe()
    }

    /// 推一条：`kind`、`at`，再并上 `more` 的几格。
    pub(crate) fn send(&self, kind: &str, at: Timestamp, more: Value) {
        let mut params = json!({"kind": kind, "at": at});
        if let (Some(params), Value::Object(more)) = (params.as_object_mut(), more) {
            params.extend(more);
        }
        let line = json!({"jsonrpc": "2.0", "method": "notice", "params": params});
        self.broadcast(line.to_string());
    }

    /// 有没有连接认领了发后台通知变成了 `claimed`（施工 TR-1）：推 `notices.claimed`。
    pub(crate) fn claimed(&self, claimed: bool) {
        let line =
            json!({"jsonrpc": "2.0", "method": "notices.claimed", "params": {"claimed": claimed}});
        self.broadcast(line.to_string());
    }

    /// 包 `package` 说 `said`（施工 VL-1，已经照包的字查过）：同一句上一次推的离 `at` 不到 [`EVERY_MS`] 的不推、交回 `false`；
    /// 推了的记下这一刻、交回 `true`。
    pub(crate) fn package(&self, package: &str, said: Said, at: Timestamp) -> bool {
        {
            let mut posted = self.posted.lock().unwrap_or_else(PoisonError::into_inner);
            let now = at.unix_millis();
            let key = (package.to_string(), said.key.clone());
            if posted
                .get(&key)
                .is_some_and(|last| now.saturating_sub(*last) < EVERY_MS)
            {
                return false;
            }
            posted.insert(key, now);
        }
        let posted = Posted {
            package: package.to_string(),
            said,
            at,
        };
        match serde_json::to_string(&posted) {
            Ok(json) => self.broadcast(format!("{PACKAGE}{json}")),
            Err(error) => {
                tracing::error!(target: "miyu::endpoint", error = %error, "notice not written");
            }
        }
        true
    }

    fn broadcast(&self, line: String) {
        if self.pushes.send(line).is_err() {
            // 没有订阅着的连接：不用说。
        }
    }
}

/// 广播来的一条 `pushed` 推给语言是 `language` 的连接的那一行：写好的照原样；包的通知照这个语言换成字，标题是包的名字。到这时包
/// 没了、那一句没了、换不成字的不推，记一行 `WARN`。碰磁盘：读包的 `human/<语言>.json`。
pub(crate) fn line(core: &Core, pushed: &str, language: &str) -> Option<String> {
    let Some(posted) = pushed.strip_prefix(PACKAGE) else {
        return Some(pushed.to_string());
    };
    let posted: Posted = serde_json::from_str(posted).ok()?;
    let packages = core.system_packages();
    let found = packages.iter().find(|found| found.id == posted.package);
    let title = found
        .and_then(|found| found.read.as_ref().ok())
        .and_then(|manifest| crate::personas::pick(&manifest.name, language))
        .unwrap_or_else(|| posted.package.clone());
    let prefix = crate::provide::said::prefix(&posted.package);
    let text = found
        .and_then(|found| {
            Human::default()
                .with_phrases(&found.files_dir(), &prefix, language)
                .ok()
        })
        .and_then(|words| words.say(&posted.said));
    let Some(text) = text else {
        tracing::warn!(target: "miyu::endpoint", package = posted.package.as_str(), key = posted.said.key.as_str(), "notice not said");
        return None;
    };
    let params = json!({"kind": "package", "package": posted.package, "title": title,
        "text": text, "at": posted.at});
    Some(json!({"jsonrpc": "2.0", "method": "notice", "params": params}).to_string())
}

#[cfg(test)]
mod tests;
