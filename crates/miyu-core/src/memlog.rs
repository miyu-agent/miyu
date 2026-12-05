//! 核心自己记内存账（`internal/designs/23-性能预算.md` F4，施工 V-4，`internal/blueprint/heap.md`「自己记账」）：排查用的，运行
//! 日志到了 `debug`（`log.level`、`MIYU_LOG`）才记（施工 ML-1，2026-12-05 主人定），没到的不看、不建文件、不醒；开始记时采一次
//! 自己的内存（RSS；Linux 上另有 PSS、私有的、匿名的、换出去的，macOS 上另有算在头上的；glibc 的堆；载入着几个会话），一行一个
//! JSON 写进 `state/logs/memory.jsonl`；之后每 [`Timing::every`] 看一眼 RSS 和会话数，变了的、离上一行够久的才采一次（施工
//! IDLE-1，[`worth`]）；一阵请求过去、安静下来时看一眼 RSS，比上一次采的时候涨了 [`Timing::grew`] 的多采一次（施工
//! V-6 下，以前两次之间每五秒看一眼）。
//! 量不出来的平台（Windows，23「后续再定」）不记。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError, Weak};
use std::time::Duration;

use serde_json::{Map, Value, json};
use tokio::sync::watch;
use tokio::time::Instant;
use tracing::level_filters::LevelFilter;

use miyu_endpoint::Core;
use miyu_heap::Stats;
use miyu_heap::usage::Usage;
use miyu_kernel::time::Timestamp;
use miyu_log::{RotatingFile, Sink};

use crate::TARGET;

/// 账记在 `state/logs/` 下的这个文件里。
pub const FILE: &str = "memory.jsonl";

/// 一份写到多大换下：换下的是 `memory.jsonl.1`，只留这一份。一分钟一行、一行三百来字节，一份够记两天多（一直在变的时候；
/// 不变的半小时一行，施工 IDLE-1）。
pub const LIMIT: u64 = 1024 * 1024;

/// 多久看一眼、变多少才采、涨多少算涨得快。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// 隔多久看一眼（[`worth`]）。
    pub every: Duration,
    /// 到点看一眼时，RSS 和上一行差了这么多字节（涨、落都算）才采（施工 IDLE-1）。
    pub moved: u64,
    /// 没变也至少隔这么久采一行（施工 IDLE-1）：知道核心还活着、这段时间一直是这么多。
    pub beat: Duration,
    /// 一阵请求过去、安静下来时（施工 V-6 下，`settle.rs`），RSS 比上一次采的时候涨了这么多字节，多采一次。
    pub grew: u64,
}

impl Default for Timing {
    /// 一分钟看一眼，差 1 MiB（比一个会话常驻的约 1.75 MB 小）或者会话数变了才采，不变的半小时采一行；涨 32 MiB 多采：打开
    /// 一个一万条事件的大会话约涨 20 MB（量尺实测），比它大的才算涨得快。以前两次之间每五秒看一眼 RSS（施工 V-4），空闲的
    /// 核心每秒因此醒一次多，施工 V-6 下改成安静下来时看；以前到点就采、写一行，空闲的核心每分钟写一次盘、读一遍
    /// `smaps_rollup`，施工 IDLE-1 改成变了才采。
    fn default() -> Timing {
        Timing {
            every: Duration::from_secs(60),
            moved: 1024 * 1024,
            beat: Duration::from_secs(30 * 60),
            grew: 32 * 1024 * 1024,
        }
    }
}

/// 记不记的开关：运行日志到了 `debug`（含 `trace`）是真。整个进程一份，换级别的那一头（`settings.rs`）照最终的级别改它。
static RECORDING: LazyLock<watch::Sender<bool>> = LazyLock::new(|| watch::channel(false).0);

/// 运行日志换成了 `filter` 这一级（起来读完配置、运行中改了 `log.level`）：到了 `debug` 的开始记，没到的停。
pub(crate) fn follow_level(filter: LevelFilter) {
    RECORDING.send_replace(filter >= LevelFilter::DEBUG);
}

/// 核心的开关：交给 [`spawn`]。
pub fn recording() -> watch::Receiver<bool> {
    RECORDING.subscribe()
}

/// 为什么采这一次。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// 开始记时：起来时运行日志已经到了 `debug`，或者运行中调到了 `debug`（施工 ML-1）。
    Start,
    /// 到点了。
    Tick,
    /// 涨得快。
    Grew,
}

impl Why {
    /// 写进那一行的说法。
    pub fn as_str(self) -> &'static str {
        match self {
            Why::Start => "start",
            Why::Tick => "tick",
            Why::Grew => "grew",
        }
    }
}

/// 涨得快不快：上一次采的时候 RSS 是 `was`，这时是 `now`。
pub fn grew(was: u64, now: u64, timing: &Timing) -> bool {
    now >= was.saturating_add(timing.grew)
}

/// 到点看了一眼，采不采（施工 IDLE-1）：`was` 是上一行的 RSS 和载入着几个会话，`now` 是这时的（RSS 读不到的是没有），
/// `since` 是离上一行多久。会话数变了、RSS 差了 [`Timing::moved`] 以上、离上一行满了 [`Timing::beat`]、RSS 读不到的采；都
/// 没有的不采：不读 `smaps_rollup`、不写盘。
pub fn worth(
    was: (u64, usize),
    now: (Option<u64>, usize),
    since: Duration,
    timing: &Timing,
) -> bool {
    let moved = now.0.is_none_or(|rss| rss.abs_diff(was.0) >= timing.moved);
    moved || now.1 != was.1 || since >= timing.beat
}

/// 一行（不带换行）：格照名字的字母先后，字节数都是整数。这个平台量不出的那几样不写（`Usage` 里没有的），没有堆的统计的
/// （不是 glibc）不写 `heap`。
pub fn line(
    at: Timestamp,
    why: Why,
    usage: &Usage,
    heap: Option<&Stats>,
    sessions: usize,
) -> String {
    let mut fields = Map::new();
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            fields.insert(key.to_string(), value);
        }
    };
    put("anon", usage.anon.map(Value::from));
    put("at", Some(json!(at)));
    put("footprint", usage.footprint.map(Value::from));
    put(
        "heap",
        heap.map(|heap| {
            json!({
                "arenas": heap.arenas,
                "free": heap.free,
                "mmapped": heap.mmapped,
                "used": heap.used,
            })
        }),
    );
    put("private", usage.private.map(Value::from));
    put("pss", usage.pss.map(Value::from));
    put("rss", Some(Value::from(usage.rss)));
    put("sessions", Some(Value::from(sessions)));
    put("swap", usage.swap.map(Value::from));
    put("why", Some(Value::from(why.as_str())));
    Value::Object(fields).to_string()
}

/// 起来以后的记账：账本，和到点采的那个任务。
pub struct Sampling {
    /// 账本：安静下来时照它看涨得快不快（[`Ledger::settled`]）。
    pub ledger: Arc<Ledger>,
    /// 起来时采一次、之后到点采的任务。
    pub task: tokio::task::JoinHandle<()>,
}

/// 起采样：量不出来的平台不起，交回没有。`logs` 是 `state/logs/`，第一次真要写的时候才建文件（施工 ML-1），打不开的记一行
/// `WARN`、这一次少一行。`recording` 是开关（生产里是 [`recording`]）：关着的时候任务一直睡，开了才采。要在 tokio 的运行时里调。
pub fn spawn(
    core: &Arc<Core>,
    logs: &Path,
    timing: Timing,
    recording: watch::Receiver<bool>,
) -> Option<Sampling> {
    if miyu_heap::usage::resident().is_none() {
        tracing::debug!(target: TARGET, "memory samples unsupported");
        return None;
    }
    let ledger = Arc::new(Ledger {
        core: Arc::downgrade(core),
        logs: logs.to_path_buf(),
        sink: OnceLock::new(),
        timing,
        on: recording.clone(),
        last: AtomicU64::new(0),
        sessions: AtomicUsize::new(0),
        wrote: Mutex::new(Instant::now()),
    });
    let task = tokio::spawn(Arc::clone(&ledger).run(recording));
    Some(Sampling { ledger, task })
}

/// 记账的那一份。
pub struct Ledger {
    core: Weak<Core>,
    /// `state/logs/`：第一次写的时候在这里建 [`FILE`]。
    logs: PathBuf,
    /// 写的那一份：第一次写的时候开（施工 ML-1），开不了的是没有。
    sink: OnceLock<Option<RotatingFile>>,
    timing: Timing,
    /// 开关：安静下来时照它决定看不看（[`Ledger::settled`]）。
    on: watch::Receiver<bool>,
    /// 上一次采的时候 RSS 多大。
    last: AtomicU64,
    /// 上一次采的时候载入着几个会话（施工 IDLE-1）。
    sessions: AtomicUsize,
    /// 上一次采是什么时候（施工 IDLE-1）。
    wrote: Mutex<Instant>,
}

impl Ledger {
    /// 开关关着时睡着等它开；开了先采一次（`start`），再 [`Ledger::tick`]，关了回来接着等。一直到核心没了、开关没人发了。
    async fn run(self: Arc<Ledger>, mut recording: watch::Receiver<bool>) {
        loop {
            while !*recording.borrow_and_update() {
                if recording.changed().await.is_err() {
                    return;
                }
            }
            if !self.take(Why::Start).await || !self.tick(&mut recording).await {
                return;
            }
        }
    }

    /// 开着的时候：每 [`Timing::every`] 看一眼，值得的采一次（[`worth`]）。开关关了交回真，核心没了、开关没人发了交回假。
    /// 看的那一眼只读 `/proc/self/status`（几微秒），直接在这里读，不交给阻塞线程：隔一分钟一次，阻塞线程闲 10 秒就收，每次都
    /// 要新起一条。
    async fn tick(self: &Arc<Ledger>, recording: &mut watch::Receiver<bool>) -> bool {
        loop {
            tokio::select! {
                () = tokio::time::sleep(self.timing.every) => {}
                changed = recording.changed() => {
                    if changed.is_err() {
                        return false;
                    }
                    if !*recording.borrow_and_update() {
                        return true;
                    }
                    continue;
                }
            }
            let Some(sessions) = loaded(&self.core).await else {
                return false;
            };
            let was = (
                self.last.load(Ordering::Acquire),
                self.sessions.load(Ordering::Acquire),
            );
            let since = self
                .wrote
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .elapsed();
            let now = (miyu_heap::usage::resident(), sessions);
            if worth(was, now, since, &self.timing) && !self.take(Why::Tick).await {
                return false;
            }
        }
    }

    /// 一阵请求过去、安静下来了（施工 V-6 下，`settle.rs` 在还了内存以后叫它）：RSS 比上一次采的时候涨了
    /// [`Timing::grew`] 以上的，多采一次。不定时看；开关关着的不看（施工 ML-1）。
    pub async fn settled(self: &Arc<Ledger>) {
        if !*self.on.borrow() {
            return;
        }
        let now = tokio::task::spawn_blocking(miyu_heap::usage::resident)
            .await
            .ok()
            .flatten();
        if now.is_some_and(|now| grew(self.last.load(Ordering::Acquire), now, &self.timing)) {
            self.take(Why::Grew).await;
        }
    }

    /// 采一次、记下这时的 RSS、写一行。核心没了的什么都不写，交回假。
    async fn take(self: &Arc<Ledger>, why: Why) -> bool {
        let Some(sessions) = loaded(&self.core).await else {
            return false;
        };
        let ledger = Arc::clone(self);
        self.sessions.store(sessions, Ordering::Release);
        *self.wrote.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
        // 写不进、量不出的都只是少一行，没有别的要做。
        drop(tokio::task::spawn_blocking(move || take(&ledger, why, sessions)).await);
        true
    }
}

/// 安静下来以后看涨得快不快（施工 V-6 下）：交给 `settle.rs`。没有账本的（量不出来的平台）什么都不做。
pub(crate) fn on_settled(ledger: Option<Arc<Ledger>>) -> crate::settle::Then {
    Box::new(move || {
        let ledger = ledger.clone();
        Box::pin(async move {
            if let Some(ledger) = ledger {
                ledger.settled().await;
            }
        })
    })
}

/// 核心还在的话，这时载入着几个会话。
async fn loaded(core: &Weak<Core>) -> Option<usize> {
    let core = core.upgrade()?;
    Some(core.loaded().await)
}

/// 采一次，先把这时的 RSS 记进账本、再写一行；量不出来的什么都不记、不写。在阻塞线程里调。
///
/// 先记后写（施工 FL-2）：行一看得见，账本里就是它的 RSS。原来先写、回到异步任务里才记，`start` 那一行刚写出去时来一次安静
/// 下来（[`Ledger::settled`]），照还没记的 0 比，多采一行 `grew`。
fn take(ledger: &Ledger, why: Why, sessions: usize) {
    let Some(usage) = miyu_heap::usage::usage() else {
        return;
    };
    ledger.last.store(usage.rss, Ordering::Release);
    let opened = ledger.sink.get_or_init(|| {
        RotatingFile::open_file(&ledger.logs, FILE, LIMIT, 1)
            .inspect_err(|error| {
                tracing::warn!(target: TARGET, error = %error, "memory samples not written");
            })
            .ok()
    });
    let Some(sink) = opened else {
        return;
    };
    let heap = miyu_heap::stats();
    sink.write_line(&line(
        crate::trash::now(),
        why,
        &usage,
        heap.as_ref(),
        sessions,
    ));
}

#[cfg(test)]
mod tests;
