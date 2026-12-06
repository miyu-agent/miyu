//! 执行器的任务表（施工 7-3，`internal/blueprint/session/tools.md`「后台命令」，`agents.md` 第四条）：后台命令活过起它的那一次
//! 调用，由这里管。核心里一张（[`Jobs`]），所有会话共用：核心看它空不空闲。
//!
//! - 一个会话 actor 一份 [`SessionJobs`]：编号照日志往后数（[`JobIds`]，和派子代理的共用一串），每次调用造一个任务端口
//!   交给工具（`run.rs`）；
//! - 输出写进会话目录的 `jobs/<编号>.out` 和末尾的几段，开头、末尾留着，中间丢掉（施工 AUD-8，`spool.rs`）；结束了接成
//!   整份、挪进 blob，把 `job.reported` 要的交回会话 actor，actor 交进内核、落了盘，才从表里拿掉：表空了，结束的记录一定
//!   都落了盘；
//! - 有计划地停下：在跑的各报一条 `restarted`，落了盘再整组杀；actor 因为别的停了（写不进去、panic、没人拿着了），整组
//!   杀掉、不记，再载入时内核补 `aborted`；
//! - 查和停（施工 7-4）：这个会话派出去的任务照日志记在 [`Roster`] 里，任务端口经它列出、读输出、停掉，后台命令和子代理
//!   都管（`query.rs`、`stop.rs`）；头经协议读后台命令的输出（施工 7-4 补），读的和 `jobs` 是同一份；
//! - 人用 `!` 打的命令跑着时的输出也在这一层写、给头读（施工 BG-1，`shell.rs`），照同一个写法，但不是任务。

mod batch;
mod gate;
mod limits;
mod output;
mod peek;
mod query;
mod roster;
mod run;
mod shell;
mod spool;
mod stop;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use tokio::sync::{mpsc, watch};

use miyu_kernel::event::{Body, Event, JobLines, JobReason, JobReported};
use miyu_kernel::id::{CallId, CommandId, JobId};
use miyu_kernel::origin::By;
use miyu_kernel::session::Input;
use miyu_kernel::time::Timestamp;
use miyu_store::blob::Blobs;
use miyu_tool::{JobPort, Process};

use crate::agents::Agents;
use crate::blocking::blocking;
use crate::job_ids::JobIds;
use crate::lines::millis;
use crate::port::Back;
use gate::Gate;
pub(crate) use limits::JobLimits;
use output::Output;
pub use peek::{Peek, peek};
pub(crate) use query::Target;
pub use query::Unreadable;
pub(crate) use roster::Roster;
use run::Port;
pub(crate) use shell::LiveShell;
pub(crate) use stop::{Who, Why};

/// 表里一项的钥匙：哪个会话 actor（一个 actor 一个号）的哪个任务。同一个会话停了又载入，前一个 actor 起的命令还没
/// 死透时编号可能重，actor 的号不会。
type Key = (u64, JobId);

/// 执行器的任务表：核心里一张，所有会话共用。
#[derive(Default)]
pub struct Jobs {
    table: Mutex<BTreeMap<Key, Entry>>,
    /// 下一个会话 actor 的号。
    owners: AtomicU64,
}

/// 表里的一条后台命令。
struct Entry {
    /// 它的进程：停下时整组杀。
    process: Arc<dyn Process>,
    /// 它的输出文件。
    output: Arc<Output>,
    /// 交给任务表的那一刻：用时从这里算。
    started: Instant,
    /// 结束已经有人报了：等着的那一头报了它自己退出，或者停下时报了 `restarted`。
    reported: bool,
}

impl Jobs {
    /// 一张空的表。
    pub fn new() -> Jobs {
        Jobs::default()
    }

    /// 有没有在跑的后台命令：结束了、记录还没落盘的也算。核心照它决定能不能空闲退出（`core.md`「停下」）。
    pub fn running(&self) -> bool {
        !self.lock().is_empty()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<Key, Entry>> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl std::fmt::Debug for Jobs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Jobs")
            .field("running", &self.lock().len())
            .finish()
    }
}

/// 一个会话 actor 的那一份。丢掉它（actor 停了）就把这个会话在跑的整组杀掉。
pub(crate) struct SessionJobs {
    shared: Arc<Shared>,
    /// 交进了内核、等这一批落了盘就从表里拿掉的。
    landing: Vec<Key>,
    /// 人打的命令跑着时的输出（施工 BG-1，`shell.rs`）。
    live: Mutex<shell::Live>,
}

/// 会话 actor 和它造的每个任务端口共用的。
struct Shared {
    table: Arc<Jobs>,
    /// 这个 actor 的号。
    owner: u64,
    /// actor 还在：停了以后交来的命令不收，当场整组杀掉。拿着表的锁看、拿着表的锁改。
    open: AtomicBool,
    /// 会话目录：输出写在它下面的 `jobs/`。
    dir: PathBuf,
    /// blob：结束了整份输出挪进这里。
    blobs: Blobs,
    /// 任务编号：这个会话一串，和派子代理的共用。
    ids: Arc<JobIds>,
    /// 结束了交回 actor 的那一头。
    backs: mpsc::UnboundedSender<Back>,
    /// 这个会话派出去的任务（施工 7-4）：actor 每落一批盘跟着记，端口查。
    roster: Mutex<Roster>,
    /// 停子代理、读它在做什么要的会话表的端口（施工 7-4）：会话表交进来了才有。
    agents: Option<Arc<Agents>>,
    /// 后台命令的输出写进一段、关上，回报落了盘，都叫一声（施工 V-6 上）：头带 `wait` 读 `job.output` 的等着它。actor 停了
    /// 跟着没了，等着的那一头就知道不用等了。
    changes: Arc<watch::Sender<u64>>,
    /// 监视的命令攒批的截法（施工 MN-1 上）：快照里的那一行省略，最多 4000 个字。后台命令的输出丢了中间的，照同一行补上
    /// （施工 AUD-8，`spool.rs`）。
    cut: miyu_kernel::session::Reports,
    /// 起它的那次调用的结果落盘以前到的先扣下（施工 RB-1，`gate.rs`）。和表的锁一起拿时先拿表的。
    gate: Mutex<Gate>,
}

/// 一条后台命令结束了，交回 actor 的：`job.reported` 的 `by`、`cause`、`body`（`kernel/session.md`「回报」第 2 条）。
#[derive(Debug)]
pub(crate) struct Ended {
    key: Key,
    by: By,
    cause: Option<CommandId>,
    reported: JobReported,
}

/// 监视的命令攒好的一批（施工 MN-1 上）：哪一条、起它的那次调用和那一轮，攒好的行。
#[derive(Debug)]
pub(crate) struct Lines {
    job: JobId,
    by: By,
    cause: Option<CommandId>,
    batch: batch::Batch,
}

impl SessionJobs {
    /// 照 `kit` 造：会话目录、blob，编号照这个会话的那一串领（和派子代理的共用），派出去的任务从名册记起（载入时照
    /// 日志建的），停子代理经会话表的端口；结束了交回 `backs`。
    pub(crate) fn new(kit: Kit, backs: mpsc::UnboundedSender<Back>) -> SessionJobs {
        let Kit {
            table,
            dir,
            blobs,
            ids,
            roster,
            agents,
            cut,
        } = kit;
        let owner = table.owners.fetch_add(1, Ordering::Relaxed);
        SessionJobs {
            shared: Arc::new(Shared {
                table,
                owner,
                open: AtomicBool::new(true),
                dir,
                blobs,
                ids,
                backs,
                roster: Mutex::new(roster),
                agents,
                changes: Arc::new(watch::Sender::new(0)),
                cut,
                gate: Mutex::new(Gate::default()),
            }),
            landing: Vec::new(),
            live: Mutex::default(),
        }
    }

    /// 落了盘的一批：派出去的任务、回报记进 [`Roster`]（施工 7-4）。有后台命令的回报的，叫一声（施工 V-6 上）：等着读它
    /// 输出的头醒来看见它不在跑了。记到 `tool.result` 的，那次调用起的命令交来的、扣着的照到的先后交回收件箱（施工 RB-1，
    /// `gate.rs`）：这时内核已经记下了它的 `job.started`。
    pub(crate) fn note(&self, events: &[Event]) {
        let mut roster = self.shared.roster();
        for event in events {
            roster.note(event);
        }
        drop(roster);
        for event in events {
            if let Body::ToolResult(result) = &event.body {
                let released = self.shared.gate().landed(result.call_id);
                for back in released {
                    #[expect(
                        clippy::let_underscore_must_use,
                        reason = "actor 正在落这一批盘，收件箱一定还开着"
                    )]
                    let _ = self.shared.backs.send(back);
                }
            }
        }
        if events
            .iter()
            .any(|event| matches!(event.body, Body::JobReported(_)))
        {
            output::bump(&self.shared.changes);
        }
        self.note_shells(events);
    }

    /// 后台命令的输出长了、结束了的信号（施工 V-6 上，[`Shared::changes`]）；人打的命令跑着时的输出长了、跑完了、记下了也是
    /// （施工 BG-1）。
    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.shared.changes.subscribe()
    }

    /// 交给调用 `call_id` 的任务端口：它起的命令自己退出了，`by` 是这次调用，`cause` 是它所在那一轮的 `cause`；跑得太久、
    /// 输出太多照 `limits` 停掉（施工 7-12 下）。
    pub(crate) fn port(
        &self,
        call_id: CallId,
        cause: Option<CommandId>,
        limits: JobLimits,
    ) -> Arc<dyn JobPort> {
        // 它的结果落盘以前，它起的命令交来的都扣下（施工 RB-1）。
        self.shared.gate().opened(call_id);
        Arc::new(Port::new(Arc::clone(&self.shared), call_id, cause, limits))
    }

    /// 一条结束到了 actor：写成内核的输入，时刻是到的那一刻；记下它，这一批落了盘再从表里拿掉（[`Self::land`]）。
    pub(crate) fn arrived(&mut self, at: Timestamp, ended: Ended) -> Input {
        self.landing.push(ended.key);
        Input::JobEnded {
            at,
            by: ended.by,
            cause: ended.cause,
            reported: ended.reported,
        }
    }

    /// 监视的命令攒好的一批到了 actor（施工 MN-1 上）：写成内核的输入，时刻是到的那一刻。
    pub(crate) fn lines(at: Timestamp, seen: Lines) -> Input {
        Input::JobLines {
            at,
            by: seen.by,
            cause: seen.cause,
            lines: JobLines {
                job: seen.job,
                text: seen.batch.text,
                lines: seen.batch.lines,
                omitted: seen.batch.omitted,
            },
        }
    }

    /// 派出去的都回报了，结束了的都落了盘（施工 V-2 再补）：没有的才能退下，不然回报没人记、子代理的那一支没人管。
    pub(crate) fn settled(&self) -> bool {
        let owner = self.shared.owner;
        self.landing.is_empty()
            && !self.shared.roster().any_running()
            && !self.shared.table.lock().keys().any(|(of, _)| *of == owner)
    }

    /// 交进内核的结束都落了盘：从表里拿掉。
    pub(crate) fn land(&mut self) {
        if self.landing.is_empty() {
            return;
        }
        let mut table = self.shared.table.lock();
        for key in self.landing.drain(..) {
            table.remove(&key);
        }
    }

    /// 有计划地停下（`agents.md` 第八条第 2 条）：这个会话在跑的，各写一条 `job.reported`（`restarted`，`by` 是内核），
    /// 带用时、到这时的输出。拿着表的锁把它们记成报了：之后它们自己退出了也不再报；在这以前自己退出、已经报了的，那一条
    /// 已经在 actor 的收件箱里了。杀掉在 [`Self::close`]，等这几条落了盘再做。
    pub(crate) async fn restarted(&self, at: Timestamp) -> Vec<Input> {
        let taken: Vec<(JobId, Arc<Output>, Instant)> = {
            let mut table = self.shared.table.lock();
            table
                .iter_mut()
                .filter(|((owner, _), entry)| *owner == self.shared.owner && !entry.reported)
                .map(|((_, job), entry)| {
                    entry.reported = true;
                    (job.clone(), Arc::clone(&entry.output), entry.started)
                })
                .collect()
        };
        let blobs = self.shared.blobs.clone();
        let cut = self.shared.cut.clone();
        let reports = blocking(move || {
            taken
                .into_iter()
                .map(|(job, output, started)| {
                    output.close();
                    let output::Stored {
                        output,
                        chars,
                        tail,
                    } = output.stored(&blobs, &cut);
                    JobReported {
                        job,
                        reason: JobReason::Restarted,
                        exit_code: None,
                        signal: None,
                        by_model: false,
                        duration_ms: Some(millis(started.elapsed())),
                        output,
                        chars,
                        tail,
                    }
                })
                .collect::<Vec<_>>()
        })
        .await;
        reports
            .into_iter()
            .map(|reported| Input::JobEnded {
                at,
                by: By::Kernel,
                cause: None,
                reported,
            })
            .collect()
    }

    /// 停下：不再收新的，这个会话还在表里的都拿掉、整组杀掉。在阻塞线程里杀：Windows 上要等 `taskkill`。
    pub(crate) async fn close(&self) {
        let shared = Arc::clone(&self.shared);
        blocking(move || shared.close()).await;
    }
}

/// 造 [`SessionJobs`] 要的、一个会话一份的几样（施工 7-3；施工 7-4 从会话 actor 挪进来，多了名册和会话表的端口）。
pub(crate) struct Kit {
    /// 核心里的那张表。
    pub(crate) table: Arc<Jobs>,
    /// 会话目录：输出写在它下面的 `jobs/`。
    pub(crate) dir: PathBuf,
    /// blob。
    pub(crate) blobs: Blobs,
    /// 任务编号：和派子代理的共用一串。
    pub(crate) ids: Arc<JobIds>,
    /// 派出去的任务：新会话是空的，载入的照日志建。
    pub(crate) roster: Roster,
    /// 会话表的端口和这个会话的编号：没交进来的停不了子代理。
    pub(crate) agents: Option<Arc<Agents>>,
    /// 监视的命令攒批的截法（施工 MN-1 上，[`miyu_kernel::session::Reports::for_lines`]）。
    pub(crate) cut: miyu_kernel::session::Reports,
}

/// actor 停了：这个会话在跑的都整组杀掉。有计划地停下的已经杀过了，这里什么都没有。
impl Drop for SessionJobs {
    fn drop(&mut self) {
        self.shared.close();
    }
}

impl Shared {
    fn roster(&self) -> MutexGuard<'_, Roster> {
        self.roster.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn gate(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 说的是命令 `job` 的一封交给 actor：起它的那次调用还没落盘的扣下（施工 RB-1，[`Gate::pass`]）。actor 已经停了、送不进去
    /// 的交回假。
    fn send(&self, job: &JobId, back: Back) -> bool {
        match self.gate().pass(job, back) {
            Some(back) => self.backs.send(back).is_ok(),
            None => true,
        }
    }

    /// 不再收新的，这个会话还在表里的都拿掉、整组杀掉、不再写输出。已经结束了的，杀也不碍事（[`Process::kill`]）。
    fn close(&self) {
        let gone: Vec<Entry> = {
            let mut table = self.table.lock();
            self.open.store(false, Ordering::Release);
            let keys: Vec<Key> = table
                .keys()
                .filter(|(owner, _)| *owner == self.owner)
                .cloned()
                .collect();
            keys.iter().filter_map(|key| table.remove(key)).collect()
        };
        for entry in gone {
            entry.output.close();
            entry.process.kill();
        }
    }

    /// 监视的命令攒好了一批（施工 MN-1 上）：还在表里、还没人报过结束的，交给 actor。拿着表的锁交，和报结束的是同一把：报了
    /// 结束以后到的不交，内核那边也就不会在结束以后再记它的行。
    fn lines(&self, key: &Key, by: &By, cause: Option<&CommandId>, batch: batch::Batch) {
        let table = self.table.lock();
        if table.get(key).is_none_or(|entry| entry.reported) {
            return;
        }
        // 送不进去的：actor 停了，命令跟着整组杀，这一批没人记也不要紧。
        self.send(
            &key.1,
            Back::JobLines(Lines {
                job: key.1.clone(),
                by: by.clone(),
                cause: cause.cloned(),
                batch,
            }),
        );
    }

    /// 等着的那一头报它自己退出了：还在表里、还没人报过的，记成报了，交给 actor。拿着表的锁交：停下时拿到锁的那一刻，报了
    /// 的都已经在 actor 的收件箱里了。actor 已经停了的，从表里拿掉：没人会落它的盘了。
    fn report(&self, ended: Ended) {
        let mut table = self.table.lock();
        let Some(entry) = table.get_mut(&ended.key) else {
            return;
        };
        if entry.reported {
            return;
        }
        entry.reported = true;
        let key = ended.key.clone();
        if !self.send(&key.1, Back::Job(ended)) {
            table.remove(&key);
        }
    }
}
