//! 以为写完了、其实没写完的块（施工 THS-2，`internal/blueprint/view.md`「种类」的 `thought`）：
//!
//! - 正文改成思考（`model.delta` 的 `rethink`）：供应商早早收了思考，接着想的那一截当正文推了出来，认出来以后那一条原地换成
//!   思考，记回它前面那一段。前面没有的另起一段，排在它前面，同翻页时的先后。
//! - 收过又来字：几块的字可以交错着来，下一块开始时收了的正文、思考，又来了字就重新打开，别的收起。表接着走，用时照头一段字
//!   到最后一段字，和 `model.called` 记的起止一样。

use miyu_kernel::accumulate::blank;

use super::{Block, Op, Projector};
use crate::entry::{Body, Entry, EntryId, Group, Thought};

impl Projector {
    /// 第 `index` 块正文（条目是 `id`）其实是思考，末尾去掉 `cut` 个字节。去完没有字的，条目拿掉。
    pub(super) fn rethink(&mut self, index: usize, id: &EntryId, cut: usize) {
        let thought = |entry| Block::Thought {
            entry,
            summary: false,
        };
        let Some(Body::Reply(reply)) = self.get(id).map(|entry| &entry.body) else {
            self.blocks.insert(index, thought(None));
            return;
        };
        let (mut text, open) = (reply.text.clone(), reply.open);
        text.truncate(text.floor_char_boundary(text.len().saturating_sub(cut)));
        // 这条正文收起的那一段接着记。
        let folded = self.folded.take().filter(|(reply, _)| reply == id);
        self.group = folded.map(|(_, group)| group);
        if blank(&text) {
            self.drop_step(id);
            self.refresh_open_group();
            self.blocks.insert(index, thought(None));
            return;
        }
        let group = match self.group.clone() {
            Some(group) => group,
            None => self.group_before(id),
        };
        self.touch(id, |entry| {
            entry.body = Body::Thought(Thought {
                group: group.clone(),
                text,
                summary: false,
                open,
                took_ms: None,
            });
        });
        self.join_group(&group, id.clone());
        self.blocks.insert(index, thought(Some(id.clone())));
    }

    /// 在 `id` 前面另起一段，编号照它。
    fn group_before(&mut self, id: &EntryId) -> EntryId {
        let group = EntryId::group(id);
        let at = self.at.get(id).copied().unwrap_or(self.entries.len());
        let entry = Entry {
            id: group.clone(),
            body: Body::Group(Group {
                open: true,
                ..Group::default()
            }),
            turn: self.turn.as_ref().map(|turn| turn.id),
            hidden: false,
            at: self.entries.get(at).map_or(self.now, |entry| entry.at),
        };
        self.entries.insert(at, entry);
        self.reindex(at);
        self.ops.push(Op::Add(group.clone()));
        self.group = Some(group.clone());
        group
    }

    /// `id` 那一条正文、思考又来字了：收过的重新打开，别的在写的收起。
    pub(super) fn resume(&mut self, id: &EntryId) {
        let closed = match self.get(id).map(|entry| &entry.body) {
            Some(Body::Reply(reply)) => !reply.open,
            Some(Body::Thought(thought)) => !thought.open,
            _ => false,
        };
        if !closed {
            return;
        }
        self.close_blocks();
        self.touch(id, |entry| match &mut entry.body {
            Body::Reply(reply) => reply.open = true,
            Body::Thought(thought) => (thought.open, thought.took_ms) = (true, None),
            _ => {}
        });
        self.ended.remove(id);
        self.settle_group(id);
    }

    /// 思考 `id` 在一段已经收起的里面：那一段照它还在不在想重算。在进行的那一段自己会算。
    pub(super) fn settle_group(&mut self, id: &EntryId) {
        let Some(Body::Thought(thought)) = self.get(id).map(|entry| &entry.body) else {
            return;
        };
        let (group, open) = (thought.group.clone(), thought.open);
        if self.group.as_ref() != Some(&group) {
            self.refresh_group(&group, open);
        }
    }
}
