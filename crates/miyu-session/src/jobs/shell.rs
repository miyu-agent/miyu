//! 人用 `!` 打的命令跑着时的输出（施工 BG-1，协议的 `shell.output`，设计 57 第四节 2026-12-07 补）：头边跑边看它刷新，不用
//! 等 `shell.ran`。不登记成任务：登记了会进她的 `jobs` 列表，结束时还会给她回报、开一轮。
//!
//! - 内核交出 `RunShell` 时开一份（[`SessionJobs::shell_started`]）：写在会话目录的 `shell/<那句话的序号>.out`，和后台命令的
//!   输出同一个写法（`output.rs`、`spool.rs`：开头、末尾留着，中间丢掉）。跑命令的工具读到一段交一段（`miyu_tool::PersonLive`）。
//! - 工具交回了跑完的样子，先记成跑完了（[`LiveShell::ended`]）再送回 actor：头读到的最后一份是整份、`running` 是假的。
//! - `shell.ran` 交进日志时（[`SessionJobs::note`]）从表里拿掉、删掉文件：之后头读它答 `unknown_shell`，照 `shell.ran` 显示。
//!   载入会话时整个 `shell/` 删掉（`open/load.rs`）：载入的会话不再跑之前的命令（内核补 `aborted`）。
//! - 写进一段、跑完、拿掉、撤回都叫一声任务那一层的信号（和后台命令共用）：头带 `wait` 读的等着它。

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard, PoisonError};

use tokio::sync::watch;

use miyu_kernel::event::{Body, Event, JobKind};
use miyu_kernel::id::Seq;
use miyu_store::jobs::create_at;
use miyu_tool::{Output as Read, PersonLive};

use super::output::{Output, bump};
use super::spool::KEPT;
use super::{SessionJobs, Shared};
use crate::TARGET;
use crate::blocking::blocking;

/// 在跑、跑完了还没记下 `shell.ran` 的几条，照那句话的序号。
pub(super) type Live = BTreeMap<Seq, Arc<LiveShell>>;

/// 一条人打的命令跑着时的输出。
pub(crate) struct LiveShell {
    /// 输出：文件建不起来的没有，读到的是空的。
    output: Option<Arc<Output>>,
    /// 还在跑：工具还没交回跑完的样子。
    running: AtomicBool,
    changes: Arc<watch::Sender<u64>>,
}

impl LiveShell {
    /// 交给跑命令的工具的那一头：读到一段写一段。
    pub(crate) fn sink(&self) -> PersonLive {
        match &self.output {
            Some(output) => {
                let output = Arc::clone(output);
                PersonLive::new(move |text| output.write(text))
            }
            None => PersonLive::none(),
        }
    }

    /// 工具交回了跑完的样子：不再写，记成跑完了，叫一声。
    pub(crate) fn ended(&self) {
        if let Some(output) = &self.output {
            output.close();
        }
        self.running.store(false, Ordering::Release);
        bump(&self.changes);
    }
}

impl std::fmt::Debug for LiveShell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveShell")
            .field("running", &self.running.load(Ordering::Acquire))
            .finish_non_exhaustive()
    }
}

impl SessionJobs {
    /// 内核交出了第 `message` 句的 `RunShell`：开一份它的输出，交回给跑它的那一头。文件建不起来的记一行，照样交回：命令照跑，
    /// 头读到的是空的。
    pub(crate) fn shell_started(&self, message: Seq) -> Arc<LiveShell> {
        let path = miyu_store::shell::output_path(&self.shared.dir, message.get());
        let output = match create_at(&path) {
            Ok(head) => Some(Arc::new(Output::new(
                path,
                head,
                KEPT,
                Arc::clone(&self.shared.changes),
            ))),
            Err(error) => {
                tracing::warn!(target: TARGET, error = %error, "shell output not created");
                None
            }
        };
        let live = Arc::new(LiveShell {
            output,
            running: AtomicBool::new(true),
            changes: Arc::clone(&self.shared.changes),
        });
        self.live().insert(message, Arc::clone(&live));
        bump(&self.shared.changes);
        live
    }

    /// 头读第 `message` 句的命令到这时的输出（协议的 `shell.output`）：在跑、跑完了还没记下 `shell.ran` 的读它的文件；还排着
    /// 没跑的（`queued`，内核照它还没跑的那几条答）是空的、在跑。都不是的（没有这一句、不是命令、已经记下了）没有。交回的
    /// future 拿着自己要的：actor 另起一个任务跑它，开文件不占 actor。
    pub(crate) fn shell_output(
        &self,
        message: Seq,
        queued: bool,
    ) -> impl Future<Output = Option<Read>> + Send + 'static {
        let live = self.live().get(&message).cloned();
        let cut = self.shared.cut.clone();
        async move {
            let Some(live) = live else {
                return queued.then(|| read(None, true));
            };
            // 先看在不在跑再读：读完到看之间写完的那一段不会被当成整份的末尾。
            let running = live.running.load(Ordering::Acquire);
            let text = match live.output.clone() {
                Some(output) => blocking(move || output.text(&cut)).await,
                None => None,
            };
            Some(read(text, running))
        }
    }

    /// 交进日志的一批里有 `shell.ran` 的，那一条从表里拿掉、删掉它的文件；排着时撤回的跟着不会再跑。都叫一声：等着的头醒来
    /// 看见它不在了。
    pub(super) fn note_shells(&self, events: &[Event]) {
        let mut changed = false;
        for event in events {
            match &event.body {
                Body::ShellRan(ran) => {
                    changed = true;
                    if let Some(live) = self.live().remove(&ran.message) {
                        self.shared.forget_shell(ran.message, &live);
                    }
                }
                Body::MessageWithdrawn(_) => changed = true,
                _ => {}
            }
        }
        if changed {
            bump(&self.shared.changes);
        }
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Shared {
    /// 第 `message` 句的输出不要了：关上、放掉写的一头（迟到的写不再落盘、不再开新的段），删掉文件。删不掉的记一行：载入时
    /// 整个清掉。
    fn forget_shell(&self, message: Seq, live: &LiveShell) {
        if let Some(output) = &live.output {
            output.discard();
        }
        if let Err(error) = miyu_store::shell::remove(&self.dir, message.get()) {
            tracing::warn!(target: TARGET, error = %error, "shell output not removed");
        }
    }
}

/// 读到的样子：照后台命令的那一种交（头读它和读 `job.output` 同一套）。
fn read(text: Option<Box<dyn miyu_tool::Text>>, running: bool) -> Read {
    Read {
        what: JobKind::Command,
        text,
        running,
        doing: Vec::new(),
    }
}
