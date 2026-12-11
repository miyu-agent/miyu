//! 搜（施工 K-1 上；不等补的那一路施工 KB-1，`internal/blueprint/knowledge.md`「怎么走」第三条第 7 款、第四条）：
//!
//! - 同步那一路（[`Knowledge::search`]）：每个库先照文件补完再搜。测评照它（搜之前补齐，分数才准）。
//! - 不等补的那一路（[`Knowledge::search_pending`]）：人经协议搜、她用工具搜走它。别处正在补的等它一会儿（[`PATIENCE`]），
//!   还没补完的照现有的索引搜；要补的少（不超过 [`SMALL`] 篇）当场补完再搜，几毫秒的事；多的（迁移刚拷进几千篇）不等，
//!   照现有的索引搜、交回要排后台的库。没补完的结果带 `partial`。

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use miyu_kernel::time::Timestamp;

use super::catch_up::{self, folder_skips};
use super::{Hit, Knowledge, KnowledgeError, Meaning, Skipped};
use crate::recall::RecallIndex;

/// 要补的不超过几篇当场补：一篇文字的文档切块写库不到一毫秒，PDF、网页要拉起抽字的小程序，几十毫秒。
const SMALL: usize = 16;

/// 不等补的搜（[`Knowledge::search_pending`]）交回的。
#[derive(Debug)]
pub struct PendingSearch {
    /// 搜到的，同 [`Knowledge::search`]。
    pub hits: Vec<Hit>,
    /// 这一趟跳过的文档，调的一方记日志。
    pub skipped: Vec<Skipped>,
    /// 要排后台补的库（调的一方 [`Knowledge::schedule`]、起活计）。
    pub pending: Vec<String>,
    /// 有库正在建、排着、要补：结果可能不全。
    pub partial: bool,
}

impl Knowledge {
    /// 照关键词搜：`only` 是只搜这几个库（人经协议写了 `kb` 的一个，她的工具照人格收窄的几个，施工 K-1 下），没有的搜
    /// 全部；几个库的照名次轮流合（每个库的第一名在前，同名次照 `only` 的先后，全部的照编号），最多 `limit` 块。搜之前照文件补。
    /// 有问句的向量 `near` 的（施工 K-2）：每个库照关键词、照意思各找 `limit` 的四倍，两路照名次合（`fuse_above`，只有照意思
    /// 那一路找到的过下限，下限照模型，[`Knowledge::with_floors`]），再轮流合；补向量是调的一方在后台做的（[`Knowledge::index_of`]），没补上的块只有关键词那一路找得到。
    ///
    /// # Errors
    ///
    /// `only` 里有不在的库；目录、索引读不了。
    pub fn search(
        &self,
        query: &str,
        only: Option<&[String]>,
        limit: usize,
        near: Option<Meaning<'_>>,
    ) -> Result<(Vec<Hit>, Vec<Skipped>), KnowledgeError> {
        let ids = self.searched(only)?;
        let floor = near.map_or(miyu_recall::FLOOR, |near| self.floor(near.model));
        let mut skipped = Vec::new();
        let mut lists = Vec::new();
        for id in ids {
            match self.catch_up(&id) {
                Ok((_, mut dropped)) => skipped.append(&mut dropped),
                Err(KnowledgeError::Unavailable(_)) => continue,
                Err(error) => return Err(error),
            }
            let shelf = self.shelf(&id);
            lists.push(fused(&shelf.index, &id, query, limit, near, floor)?);
        }
        Ok((merged(lists, limit), skipped))
    }

    /// 不等补的搜：几个库照 [`Knowledge::search`] 合，只是不等补（见本文件开头）。
    ///
    /// # Errors
    ///
    /// `only` 里有不在的库；目录、索引读不了。
    pub fn search_pending(
        &self,
        query: &str,
        only: Option<&[String]>,
        limit: usize,
        near: Option<Meaning<'_>>,
    ) -> Result<PendingSearch, KnowledgeError> {
        let floor = near.map_or(miyu_recall::FLOOR, |near| self.floor(near.model));
        let mut found = PendingSearch {
            hits: Vec::new(),
            skipped: Vec::new(),
            pending: Vec::new(),
            partial: false,
        };
        let mut lists = Vec::new();
        for id in self.searched(only)? {
            match self.caught_if_small(&id, &mut found) {
                Ok(()) => {}
                Err(KnowledgeError::Unavailable(_)) => continue,
                Err(error) => return Err(error),
            }
            let shelf = self.shelf(&id);
            lists.push(fused(&shelf.index, &id, query, limit, near, floor)?);
        }
        found.hits = merged(lists, limit);
        Ok(found)
    }

    /// 搜哪几个库：`only` 的（都得在），没有的全部。
    fn searched(&self, only: Option<&[String]>) -> Result<Vec<String>, KnowledgeError> {
        match only {
            Some(ids) => {
                for id in ids {
                    self.dir(id)?;
                }
                Ok(ids.to_vec())
            }
            None => self.ids(),
        }
    }

    /// 库 `id` 不等补：别处在补的等它一会儿（[`PATIENCE`]，小库补完也就几毫秒），还在补的不碰；扫出来要补的少当场补完
    /// （排着的一起拿出队列），多的没排过的记进 `found.pending`。没补完的都让 `found.partial`。
    fn caught_if_small(&self, id: &str, found: &mut PendingSearch) -> Result<(), KnowledgeError> {
        let shelf = self.shelf(id);
        let Some(only_one) = patient_lock(&shelf.catching_up) else {
            self.documents(id)?.usable()?;
            found.partial = true;
            return Ok(());
        };
        let scanned = self.scanned(id, &shelf)?;
        if scanned.changed.len() <= SMALL {
            let caught = self.caught_scanned(id, &shelf, scanned)?;
            drop(only_one);
            self.unschedule(id);
            // 放下补的锁、拿出队列以后才报建好了（施工 KB-2）。
            self.announce(id, caught.rebuilt);
            found.skipped.extend(caught.skipped);
            return Ok(());
        }
        found
            .skipped
            .extend(folder_skips(&scanned.folders, scanned.skipped));
        if !self.is_scheduled(id) {
            found.pending.push(id.to_string());
        }
        found.partial = true;
        Ok(())
    }
}

/// 别处在补的最多等多久：小库补完、后台收尾也就几毫秒；大库的不等（搜不能卡在补上）。
const PATIENCE: Duration = Duration::from_millis(250);

/// 隔多久再试一次补的锁。
const GLANCE: Duration = Duration::from_millis(5);

/// 试着拿补的锁，拿不到的隔 [`GLANCE`] 再试，过了 [`PATIENCE`] 还拿不到的不拿。
fn patient_lock(lock: &Mutex<()>) -> Option<MutexGuard<'_, ()>> {
    let started = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) if started.elapsed() < PATIENCE => {
                std::thread::sleep(GLANCE);
            }
            Err(TryLockError::WouldBlock) => return None,
        }
    }
}

/// 几个库搜到的照名次轮流合（每个库的第一名在前，同名次照库的先后），最多 `limit` 块。
fn merged(lists: Vec<Vec<Hit>>, limit: usize) -> Vec<Hit> {
    let mut lists: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut hits = Vec::new();
    for _ in 0..limit {
        for found in &mut lists {
            hits.extend(found.next());
        }
    }
    hits.truncate(limit);
    hits
}

/// 库 `kb` 里照关键词、照意思（有问句的向量的）各找 `limit` 的四倍，两路照名次合，取 `limit` 块（施工 K-2，同记忆的回合库
/// 那一套，`memory/past.rs`）；只有照意思那一路找到的过 `floor`（施工 K-2 修）。
fn fused(
    index: &RecallIndex,
    kb: &str,
    query: &str,
    limit: usize,
    near: Option<Meaning<'_>>,
    floor: f32,
) -> Result<Vec<Hit>, KnowledgeError> {
    let wide = limit.saturating_mul(4);
    let words = index.search(query, wide)?;
    let close = match near {
        Some(near) => index.nearest(near.model, near.vector, wide)?,
        None => Vec::new(),
    };
    let keys: Vec<String> = words.iter().map(|hit| hit.key.clone()).collect();
    let similar: Vec<(String, f32)> = close
        .iter()
        .map(|hit| (hit.key.clone(), hit.similar))
        .collect();
    // 合完照键找回字和时刻：两路交回的是同一块的同一份。
    let mut found: BTreeMap<String, (String, Timestamp)> = close
        .into_iter()
        .map(|hit| (hit.key, (hit.text, hit.at)))
        .collect();
    found.extend(words.into_iter().map(|hit| (hit.key, (hit.text, hit.at))));
    Ok(miyu_recall::fuse_above(&keys, &similar, floor)
        .into_iter()
        .filter_map(|key| {
            let (text, at) = found.remove(&key)?;
            catch_up::hit(kb, &key, &text, at)
        })
        .take(limit)
        .collect())
}
