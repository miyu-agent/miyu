//! 有效历史另记的一张表：不再回传的思考（施工 AN-1，`internal/blueprint/kernel/history.md`「不再回传的思考」）。
//!
//! 供应商拒过发回去的思考（Claude 5 这一代的签名绑着产生它时的前缀），那一条 `model.called` 记着 `thinking_dropped`：这一家驱动
//! 在第 `seen` 条及以前产生的思考，以后这个会话再也不发，前缀才和去掉它们重发的那一次逐字节一样。那一条会被压缩换掉、被撤销
//! 拿走，所以另记一张表：一家驱动记最大的 `seen`，只往前走；撤销、恢复、压缩都不动它（去掉了的不再放回去）。

use std::collections::BTreeMap;

use crate::block::Block;
use crate::event::{Body, Event};
use crate::id::{DriverFamily, Seq};

/// 每一家驱动的思考到第几条为止不再回传。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Dropped {
    through: BTreeMap<DriverFamily, Seq>,
}

impl Dropped {
    /// 记下这一条带来的变化：带 `thinking_dropped` 的 `model.called`，那一家照大的记它的 `seen`。
    pub(super) fn note(&mut self, event: &Event) {
        let Body::ModelCalled(called) = &event.body else {
            return;
        };
        let Some(dropped) = &called.thinking_dropped else {
            return;
        };
        let through = self
            .through
            .entry(dropped.driver.clone())
            .or_insert(called.seen);
        *through = (*through).max(called.seen);
    }

    /// 第 `seq` 条回复里的块，照回传的规矩：思考的私有数据是记过的那一家的、`seq` 不大于记下的，去掉私有数据，字留着。驱动只
    /// 回传带着自己私有数据的思考，所以那一家不再发它们，别家发出去的字节不变。一条都没记过的原样交回。
    pub(super) fn replayable(&self, seq: Seq, mut blocks: Vec<Block>) -> Vec<Block> {
        if self.through.is_empty() {
            return blocks;
        }
        for block in &mut blocks {
            if let Block::Reasoning(thought) = block
                && thought.private.as_ref().is_some_and(|private| {
                    self.through
                        .get(&private.driver)
                        .is_some_and(|through| seq <= *through)
                })
            {
                thought.private = None;
            }
        }
        blocks
    }
}

#[cfg(test)]
mod tests;
