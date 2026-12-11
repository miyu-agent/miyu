//! 搜（施工 K-1 上；施工 KB-1 从 `knowledge.rs` 拆出来）：每个库先照文件补完再搜，几个库照名次轮流合。

use std::collections::BTreeMap;

use miyu_kernel::time::Timestamp;

use super::catch_up;
use super::{Hit, Knowledge, KnowledgeError, Meaning, Skipped};
use crate::recall::RecallIndex;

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
