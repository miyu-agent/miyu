//! 后台补（施工 K-11 起、KB-1 接手，`internal/blueprint/knowledge.md`「怎么走」第三条第 7 款）：人经协议列库、搜，她用工具搜，
//! 都不等补，要补的库排进这里的队列，一个活计挨个补。
//!
//! - 队列是一个集合：排了、还没补完的库在里面，正在补的那个也在（补完才拿掉），列出来照它报 `indexing`。同一个库排几次都是
//!   一项。补的那一刻文件又变了的，这一趟补不到，下一次列库、搜的时候扫得出来再排。
//! - 同一刻只有一个活计（`worker`）：起不起、退不退和队列在同一把锁里判，排进来的要么被正在跑的那个看见，要么由排的一方
//!   起一个新的，不会排着没人补（#90 的活计看空了、锁还没放的那一刻排进来的，原来要等下一次列库）。
//! - 一趟里一个库只补一次，补过又排上的（补完以后才排进来的新活）等这一轮的别的库都补过再补，正在改的库堵不住后面的。
//! - 同步那一路（`caught`）补完了的拿出队列：补完就不在建了。
//! - 这一层不记日志：跳过的文档、补不了的原因码交回给调的一方记。原因码里没有库名、没有路径（运行日志不写人起的名字和
//!   路径，`internal/blueprint/log.md` 第七节）。

use std::collections::BTreeSet;
use std::sync::{MutexGuard, PoisonError};

use super::catch_up::folder_skips;
use super::{Base, Knowledge, KnowledgeError, Skipped};

/// 排着的库、活计在不在跑。
#[derive(Debug, Default)]
pub(super) struct Queue {
    waiting: BTreeSet<String>,
    worker: bool,
}

/// 后台补不了的一个库为什么，写成原因码（`db`、`io`、`unavailable`、`unknown_base`、`other`）：调的一方照它记一行运行日志。
pub type Problem = &'static str;

/// 列库不等补（`list_pending`）交回的：照索引现有的列出来、这一趟跳过的、真要补的那几个库的编号
/// （已经排着的、别处正在补的不在里面：别为它们再排一份）。
#[derive(Debug)]
pub struct PendingList(pub Vec<Base>, pub Vec<Skipped>, pub Vec<String>);

/// 补的时候 panic 了也放下 `worker`，不然再也起不了活计。好好退的在看空的那把锁里放下，这里不碰：那时可能已经有新的活计。
struct Working<'a>(&'a Knowledge);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.queue().worker = false;
        }
    }
}

impl Knowledge {
    /// 列库不等补的那一路：照索引现有的样子列，扫一遍指纹判哪几个要补，要补的带 `indexing: true`，真补的调的一方排后台。
    /// 这一回一块都不重建：`documents`/`chunks` 是补之前索引里的数，后台补完、下一回列就对。挂的目录用不了的带 `error`，
    /// 同 [`Knowledge::list`]；什么都不排，排的是调的一方（[`Knowledge::schedule`]）。
    ///
    /// # Errors
    ///
    /// 知识库的目录、索引读不了。
    pub fn list_pending(&self) -> Result<PendingList, KnowledgeError> {
        let mut bases = Vec::new();
        let mut skipped = Vec::new();
        let mut pending = Vec::new();
        for id in self.ids()? {
            let shelf = self.shelf(&id);
            match self.scanned(&id, &shelf) {
                Ok(scanned) => {
                    let has_work = scanned.has_work();
                    if has_work && !self.is_scheduled(&id) {
                        pending.push(id.clone());
                    }
                    skipped.extend(folder_skips(&scanned.folders, scanned.skipped));
                    let mut base = self.counted(&id, None)?;
                    // 要补的、排着的、别处正在补的都算在建（后两样 `counted` 已经算上）。
                    base.indexing = base.indexing || has_work;
                    bases.push(base);
                }
                Err(KnowledgeError::Unavailable(why)) => {
                    bases.push(self.counted(&id, Some(why))?);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(PendingList(bases, skipped, pending))
    }

    /// 把 `ids` 排进后台的队列（已经排着的不重复），只登记；补的是 [`Knowledge::run_running`]。
    pub fn schedule(&self, ids: &[String]) {
        self.queue().waiting.extend(ids.iter().cloned());
    }

    /// 补库 `id`（拿补的锁、扫、有活的补），补完、出错都拿出队列：出错的不会一直「在建」，下一次列库扫得出还要补再排。
    ///
    /// # Errors
    ///
    /// 没有这个库；目录、索引读不了。
    pub fn catch_up_one(&self, id: &str) -> Result<Vec<Skipped>, KnowledgeError> {
        let done = self.caught_if_needed(id);
        self.unschedule(id);
        let (skipped, rebuilt) = done?;
        // 放下补的锁、拿出队列以后才报建好了（施工 KB-2）。
        self.announce(id, rebuilt);
        Ok(skipped)
    }

    /// 后台的活计：队列里还有的挨个补，补光了退。已经有活计在跑的当场退（那一个会看见新排进来的）。阻塞，调的一方放在
    /// 阻塞线程里。交回跳过的文档和补不了的原因码（[`Problem`]），日志由调的一方记。
    pub fn run_running(&self) -> (Vec<Skipped>, Vec<Problem>) {
        let mut skipped = Vec::new();
        let mut problems = Vec::new();
        {
            let mut queue = self.queue();
            if queue.worker || queue.waiting.is_empty() {
                return (skipped, problems);
            }
            queue.worker = true;
        }
        let _working = Working(self);
        let mut done: BTreeSet<String> = BTreeSet::new();
        loop {
            let next = {
                let mut queue = self.queue();
                let next = queue
                    .waiting
                    .iter()
                    .find(|id| !done.contains(id.as_str()))
                    .cloned();
                match next {
                    Some(id) => id,
                    // 光了：退和看空在同一把锁里，之后排进来的由排的一方起新的活计。
                    None if queue.waiting.is_empty() => {
                        queue.worker = false;
                        return (skipped, problems);
                    }
                    // 剩下的都是这一趟补过、补完以后又排进来的：新的一轮。
                    None => {
                        done.clear();
                        continue;
                    }
                }
            };
            match self.catch_up_one(&next) {
                Ok(found) => skipped.extend(found),
                Err(error) => problems.push(code(&error)),
            }
            done.insert(next);
        }
    }

    /// 排着（含正在补）没有：`counted` 的 `indexing` 照它。
    pub(super) fn is_scheduled(&self, id: &str) -> bool {
        self.queue().waiting.contains(id)
    }

    /// 补完了，拿出队列（后台补完、同步那一路补完都调）。
    pub(super) fn unschedule(&self, id: &str) {
        self.queue().waiting.remove(id);
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 拿补的锁扫一遍，有活的照这一份扫的补（只扫一遍），交回跳过的、重建过没有。
    fn caught_if_needed(&self, id: &str) -> Result<(Vec<Skipped>, bool), KnowledgeError> {
        let shelf = self.shelf(id);
        let _only_one = shelf
            .catching_up
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let scanned = self.scanned(id, &shelf)?;
        if !scanned.has_work() {
            return Ok((folder_skips(&scanned.folders, scanned.skipped), false));
        }
        let caught = self.caught_scanned(id, &shelf, scanned)?;
        Ok((caught.skipped, caught.rebuilt))
    }
}

/// 补不了的原因码：错的种类，不带原话（原话里有路径、库名）。
fn code(error: &KnowledgeError) -> Problem {
    match error {
        KnowledgeError::UnknownBase => "unknown_base",
        KnowledgeError::Unavailable(_) => "unavailable",
        KnowledgeError::Db(_) => "db",
        KnowledgeError::Io(_) => "io",
        _ => "other",
    }
}
