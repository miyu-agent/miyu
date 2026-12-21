//! 有效历史：投影要用的那一段（`internal/designs/03-事件模型.md` 第七节「有效历史」）。
//!
//! 从最近一次压缩算起，去掉撤销掉的回合。账本（[`crate::ledger`]）查过的事件才交给这里，
//! 这里只留还要发给模型的那些。压缩一次就丢掉更早的；撤销一次，撤掉的先放在一边，下一轮开始、
//! 压缩了才丢（`history/undo.rs`）。所以占的内存随上下文窗口走，不随日志走（`07-存储.md` 第七节）。
//!
//! 撤销能撤掉压缩（施工 6-9）：更早的那一段从日志读回来，从留着一切的一份（[`History::whole`]）收起，收完落到
//! 检查点上（[`History::settle`]，`internal/blueprint/kernel/history.md`「从日志的一段重建」）。载入也这样重建。
//!
//! 压缩以后多出来的容量放掉（施工 V-37 上）：不然压缩以前长到多少条，就一直占着多少条的地方。
//!
//! 会话闲下来以后连这一段的正文也不留（施工 LW-10 下，`history/shelf.rs`）：收成槽，只记序号，要用时由执行器从日志原样读回。

use std::collections::{BTreeMap, BTreeSet};

use crate::event::{Body, Event, Span};
use crate::id::{ContentHash, JobId, Seq, SessionId};

mod jobs;
mod kept;
mod mark;
mod point;
mod shelf;
mod states;
mod thinking;
mod todos;
mod undo;

pub use jobs::Dispatched;
pub use kept::Standing;
pub use point::Point;
pub use shelf::Missing;
pub use states::touches as touches_states;
pub(crate) use todos::clears;

/// 压缩以后空着多少条以上才缩（施工 V-37 上，[`fit`]）。一条 `Event` 占 512 字节，256 条是 128 KB。
const SLACK: usize = 256;

/// 一个会话的有效历史：最近一次压缩的检查点，加上它之后还有效的事件。
///
/// 投影时检查点排在最前面，后面是 [`History::events`]，照日志的先后。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    /// 最近一次压缩的检查点（`context.compacted`）。日志里它排在被动压缩保下来的尾巴后面，
    /// 投影里却要排在最前，所以单独放。
    checkpoint: Option<Event>,
    /// 检查点之后还有效的事件，照日志的先后。被动压缩保下来的尾巴也在这里。
    events: Vec<Event>,
    /// 还能恢复的几次撤销，各拿走了哪些事件（照日志的先后），最近的一次在最后。
    undone: Vec<Vec<Event>>,
    /// 留着一切的那一份（[`History::whole`]）：压缩替代掉的不丢。
    whole: bool,
    /// 最近一个检查点里重读的文件的原文，照 blob 找（施工 6-5）：原文不进日志，由执行器交进来。
    recalled: BTreeMap<ContentHash, String>,
    /// 派出去过的任务（施工 7-2，`history/jobs.rs`）：压缩不丢，撤销、恢复跟着标。父会话也记在那里（施工 C-2）。
    jobs: jobs::Jobs,
    /// 写过的待办（施工 D-3，`history/todos.rs`）：压缩不丢，撤销、恢复跟着标。
    todos: todos::Todos,
    /// 包写过的状态（施工 TW-1，`history/states.rs`）：压缩不丢，撤销、恢复跟着标。
    states: states::States,
    /// 常驻的事实（施工 KF-1，`history/kept.rs`）：压缩不丢，撤销、恢复跟着标。
    kept: kept::Kept,
    /// 不再回传的思考（施工 AN-1，`history/thinking.rs`）：压缩、撤销都不动。
    thinking: thinking::Dropped,
    /// 这个会话自己的编号（施工 O-13 下）：内核造会话、载入、撤销后重建时设上，组装器照它认出别的线替她发进群里的话。
    /// 测试里自己拼的、`history` 读的没有。
    own: Option<SessionId>,
    /// 分叉来源（施工 C-8 上）：底子里那个会话自己的回复也算这个会话的线，群聊近况不把它们再渲染成 `[you]` 行。
    forked_from: Option<SessionId>,
    /// 闲下来收成了槽（施工 LW-10 下，`history/shelf.rs`）：这时检查点、事件、放在一边的几截都是空的，整条要从日志读回来放回。
    shelf: Option<shelf::Shelf>,
}

impl History {
    /// 留着一切的一份（施工 6-4）：压缩替代掉的不丢，`context.compacted` 自己也照先后留在 [`History::events`] 里，
    /// 没有检查点；撤销、恢复、撤回照同一套规矩算。`history` 照它算日志里哪些还算数。
    pub fn whole() -> History {
        History {
            whole: true,
            ..History::default()
        }
    }

    /// 放进现在这个检查点里重读的文件的原文（施工 6-5）：压完时照执行器交回的，别的时候照 `Input::Recalled`（施工
    /// 6-9）。
    pub fn recall(&mut self, texts: BTreeMap<ContentHash, String>) {
        self.recalled.extend(texts);
    }

    /// 记下这是会话 `id` 的有效历史（施工 O-13 下）。
    #[must_use]
    pub fn owned_by(mut self, id: SessionId) -> History {
        self.own = Some(id);
        self
    }

    /// 记下这个会话是从会话 `id` 分叉出来的（施工 C-8 上）。
    #[must_use]
    pub fn forked_from(mut self, id: SessionId) -> History {
        self.forked_from = Some(id);
        self
    }

    /// 这个会话自己的编号；没设的没有（[`History::owned_by`]）。
    pub fn own(&self) -> Option<&SessionId> {
        self.own.as_ref()
    }

    /// 线 `line` 是不是这个会话自己的：它自己，或者它分叉的来源（施工 C-8 上）。没设编号的（测试里自己拼的）都不是。
    pub fn is_own(&self, line: &SessionId) -> bool {
        self.own.as_ref() == Some(line) || self.forked_from.as_ref() == Some(line)
    }

    /// 重读的文件 `blob` 的原文；没交进来的没有（施工 6-5）。
    pub fn recalled(&self, blob: &ContentHash) -> Option<&str> {
        self.recalled.get(blob).map(String::as_str)
    }

    /// 派出去过的编号是 `job` 的任务（施工 7-2）：标题、种类、派它的那一轮撤掉了没有。压缩换掉了派它的那一条也在；没派过
    /// 的没有。
    pub fn dispatched(&self, job: &JobId) -> Option<&Dispatched> {
        self.jobs.get(job)
    }

    /// 在这几轮里派出去过的任务，照编号（施工 7-8）：撤销这几轮时停掉还在跑的。
    pub fn dispatched_in(&self, span: Span<'_>) -> Vec<JobId> {
        self.jobs.in_span(span).collect()
    }

    /// 在会话 `session` 里跑的子代理：编号和派它时记下的（施工 7-7）。子代理发来的留言照发消息的会话认出是哪一个，标签里
    /// 写它的编号、标题。不是这个会话派的子代理的没有。
    pub fn subagent(&self, session: &SessionId) -> Option<(JobId, &Dispatched)> {
        self.jobs.in_session(session)
    }

    /// 第 `seq` 条在子会话（子代理、分叉出来的）自己那一段里（施工 PM-1）：渲染照它把人切进来直接说的话和父会话写的交代
    /// 分开。主会话、分叉出来的底子里父会话那一段的都不算：底子照父会话的原样渲染，前缀才和父会话一样。
    pub fn childs_own(&self, seq: Seq) -> bool {
        self.jobs.childs_own(seq)
    }

    /// 会话 `session` 发来的话是别的会话发来的（施工 C-2，`internal/blueprint/cross-session.md` 第四条第 1 款）：它不是这个
    /// 会话的父会话，也不是这个会话派的子代理（派它的那一轮撤掉了的也算派过）。渲染、`history` 照它写标签、「谁」。
    pub fn is_peer(&self, session: &SessionId) -> bool {
        !self.jobs.is_parent(session) && self.jobs.in_session(session).is_none()
    }

    /// 只记派出去的任务，不留这一条（施工 7-2）：载入时，有效历史重建的那一段以前的事件照它过一遍，派出去过的任务才是
    /// 全的（`kernel/history.md`「从日志的一段重建」）。
    pub fn note(&mut self, event: &Event) {
        self.jobs.note(event);
        self.todos.note(event);
        self.states.note(event);
        self.kept.note(event);
        self.thinking.note(event);
    }

    /// 第 `seq` 条回复里的块 `blocks`，照回传的规矩（施工 AN-1，`history/thinking.rs`）：供应商拒过、记下不再回传的思考去掉
    /// 那一家的私有数据，字留着；思考是不是摘要只给头看，一律去掉（施工 THS-1），有没有它，请求一个字节都不差；别的原样。
    /// 组装 assistant 消息时照它。
    pub fn replayable(
        &self,
        seq: Seq,
        mut blocks: Vec<crate::block::Block>,
    ) -> Vec<crate::block::Block> {
        for block in &mut blocks {
            if let crate::block::Block::Reasoning(thought) = block {
                thought.summary = false;
            }
        }
        self.thinking.replayable(seq, blocks)
    }

    /// 当前的待办（施工 D-3）：最近一份没撤掉的 `todo.written`，压缩换掉了那一条也在。没写过的没有；清空了的是空的。
    pub fn todos(&self) -> Option<&[crate::event::Todo]> {
        self.todos.current()
    }

    /// 每个包当前的状态（施工 TW-1）：最近一份没撤掉的，压缩换掉了那一条也在；清掉了的不在。
    pub fn package_states(&self) -> std::collections::BTreeMap<String, crate::event::State> {
        self.states.current()
    }

    /// 常驻的事实（施工 KF-1）：每一种（同一个 `by`、同一个类别）最近一块没撤掉的带 `keep` 的，照它的序号排；压缩换掉了
    /// 那一条也在。
    pub fn standing(&self) -> Vec<Standing> {
        self.kept.standing()
    }

    /// 最近一次写是因为全部做完而清空的：做完的那一份（施工 D-3 补）。别的是空的。
    pub fn todos_finished(&self) -> &[crate::event::Todo] {
        self.todos.finished()
    }

    /// 派出去过的任务照 `before` 那一份的（施工 7-2）：撤掉压缩时从读回的一段重建了有效历史，那一段以前派的只有原来那份
    /// 记着。待办、包的状态、不再回传的思考（施工 AN-1）一样。
    pub fn jobs_from(&mut self, before: &History) {
        self.jobs = before.jobs.clone();
        self.todos = before.todos.clone();
        self.states = before.states.clone();
        self.kept = before.kept.clone();
        self.thinking = before.thinking.clone();
    }

    /// 最近一次压缩的检查点；没压缩过就没有。
    pub fn checkpoint(&self) -> Option<&Event> {
        self.checkpoint.as_ref()
    }

    /// 检查点之后还有效的事件，照日志的先后。
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// 最近一次撤销拿走的事件，照日志的先后；没有能恢复的撤销就是空的。重做照它找要重发的那几句（`session/redo.rs`）。
    pub fn last_undone(&self) -> &[Event] {
        self.undone.last().map_or(&[], Vec::as_slice)
    }

    /// 有效历史的前一段：检查点照留，之后的事件只留第 `upto` 条及以前的，放在一边的撤销不要。压缩的摘要请求照它
    /// 组装（`compaction.md` 第三条第 3 条）：第 `upto` 条刚写下时的有效历史就是这样，后来撤掉、撤回的照样不在。
    pub fn until(&self, upto: Seq) -> History {
        History {
            checkpoint: self.checkpoint.clone(),
            events: self
                .events
                .iter()
                .filter(|event| event.seq <= upto)
                .cloned()
                .collect(),
            undone: Vec::new(),
            whole: self.whole,
            recalled: self.recalled.clone(),
            jobs: self.jobs.clone(),
            todos: self.todos.clone(),
            states: self.states.clone(),
            kept: self.kept.clone(),
            thinking: self.thinking.clone(),
            own: self.own.clone(),
            forked_from: self.forked_from.clone(),
            shelf: None,
        }
    }

    /// 有效历史的后一段：检查点照留，之后的事件只留第 `cut` 条以后的，放在一边的撤销不要（施工 6-6 中）。摘要请求超长
    /// 截掉最老的几组再试时，照 `until(N)` 再截它组装（`compaction.md` 第三条第 10 条）。
    pub fn after(&self, cut: Seq) -> History {
        History {
            checkpoint: self.checkpoint.clone(),
            events: self
                .events
                .iter()
                .filter(|event| event.seq > cut)
                .cloned()
                .collect(),
            undone: Vec::new(),
            whole: self.whole,
            recalled: self.recalled.clone(),
            jobs: self.jobs.clone(),
            todos: self.todos.clone(),
            states: self.states.clone(),
            kept: self.kept.clone(),
            thinking: self.thinking.clone(),
            own: self.own.clone(),
            forked_from: self.forked_from.clone(),
            shelf: None,
        }
    }

    /// 检查点之后还有效的事件，照每次请求当时看到的样子排好（03 第六节「照每次请求
    /// 看到的范围排」）。投影照这个先后一条条渲染。
    ///
    /// 以回复为界切段：一段是上一次请求看到的之后、下一次请求看到的为止。每一段里，
    /// 先是这一段开头的那条回复，接着是它的工具结果，按调用的先后；然后是这一段里
    /// 别的事件，照日志的先后。第一条回复之前的那一段照日志的先后。
    pub fn ordered(&self) -> Vec<&Event> {
        // 每条回复看到了第几条为止。账本保证它一次比一次大（02 第九节），所以可以当段的边界。
        let seen: Vec<Seq> = self
            .events
            .iter()
            .filter_map(|event| match &event.body {
                Body::MessageAssistant(reply) => Some(reply.seen),
                _ => None,
            })
            .collect();
        let segment = |event: &Event| seen.partition_point(|&boundary| boundary < event.seq);
        let mut ordered = Vec::with_capacity(self.events.len());
        // 事件照序号排着（日志的先后）的，一段就是连着的一截，直接照段写进去（施工 V-17 下：每次请求都要排一遍，不再先
        // 分段再拼）；不是的照段分开再拼。段 0 是第一条回复看到的那些；段 k 从第 k 条回复看到的之后开始。
        if self.events.windows(2).all(|pair| pair[0].seq < pair[1].seq) {
            let mut rest = self.events.as_slice();
            while let Some(first) = rest.first() {
                let at = segment(first);
                let end = rest.partition_point(|event| segment(event) == at);
                let (run, after) = rest.split_at(end);
                reply_first(run.iter(), &mut ordered);
                rest = after;
            }
        } else {
            let mut segments: Vec<Vec<&Event>> = vec![Vec::new(); seen.len() + 1];
            for event in &self.events {
                segments[segment(event)].push(event);
            }
            for run in segments {
                reply_first(run.into_iter(), &mut ordered);
            }
        }
        ordered
    }

    /// 第 `after` 条以后调过的工具名（施工 R-6 上，抽取照它判这一段她自己记过没有）：照 [`History::ordered`] 的那些，
    /// 撤掉的回合不算，口径和渲染的那一段一样。
    pub fn called_since(&self, after: Seq) -> BTreeSet<String> {
        self.ordered()
            .into_iter()
            .filter(|event| event.seq > after)
            .filter_map(|event| match &event.body {
                Body::MessageAssistant(reply) => Some(reply.blocks.iter()),
                _ => None,
            })
            .flatten()
            .filter_map(|block| match block {
                crate::block::Block::ToolCall(call) => Some(call.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// 落到检查点上（施工 6-9）：事件里有 `context.compacted` 的，最近的那一条当检查点，换掉原来的；事件只留序号大于
    /// 它的 `upto`、不是 `context.compacted` 的；重读的原文清掉。交回检查点换了没有。放在一边的不动：里面的压缩，等
    /// 恢复放回来再落。
    ///
    /// 留着一切的那一份（[`History::whole`]）调过它，就成了平时那一份：从日志的一段重建就是这样收完的。平时那一份的
    /// 事件里只有恢复放回来的才有压缩。成了平时那一份，工具结果里改了的文件的原文也去掉（同 [`History::append`]，施工 V-18）：
    /// 重建的和一路追加的一样，收成槽再放回的也一样（施工 LW-10 下，`history/shelf.rs`）。
    pub fn settle(&mut self) -> bool {
        if self.whole {
            let all = self
                .events
                .iter_mut()
                .chain(self.undone.iter_mut().flatten());
            all.chain(self.checkpoint.as_mut()).for_each(forget_texts);
        }
        self.whole = false;
        let Some(k) = self
            .events
            .iter()
            .rposition(|event| matches!(event.body, Body::ContextCompacted(_)))
        else {
            return false;
        };
        let checkpoint = self.events.remove(k);
        if let Body::ContextCompacted(compacted) = &checkpoint.body {
            let upto = compacted.upto;
            self.events
                .retain(|kept| kept.seq > upto && !matches!(kept.body, Body::ContextCompacted(_)));
            fit(&mut self.events);
        }
        self.checkpoint = Some(checkpoint);
        self.recalled.clear();
        true
    }

    /// 追加一条账本查过的事件。
    ///
    /// 压缩：换上新的检查点，序号在它 `upto` 之前的事件和旧的检查点一起丢掉，
    /// 新摘要里已经包着它们；留着一切的那一份（[`History::whole`]）什么都不丢，压缩照先后留成一条。撤销：撤掉的回合连同跟着撤的话拿走，先放在一边；恢复：放回原处
    /// （`history/undo.rs`）；下一轮开始、压缩了，放在一边的就丢掉。撤回：丢掉撤回的消息。`turn.reverted`、
    /// `turn.unreverted`、`message.withdrawn` 本身用过就丢，它们不进上下文。其余的照先后留着。放回来的里面有压缩的（撤掉
    /// 压缩的那一次撤销放在一边的），再落到检查点上（[`History::settle`]）。每一条都先记派出去的任务（[`History::note`]）。
    /// 工具结果里改了的文件的原文去掉，只留哈希（施工 V-18）；留着一切的那一份照留。收成了槽的（`history/shelf.rs`）先另放着，
    /// 放回来时再照先后接上。
    pub fn append(&mut self, mut event: Event) {
        self.note(&event);
        if !self.whole {
            forget_texts(&mut event);
        }
        if let Some(event) = self.hold(event) {
            self.apply(event);
        }
    }

    /// 收一条记过任务、待办、包的状态的事件：压缩、撤销、恢复、撤回照 [`History::append`] 说的规矩，其余的照先后留着。
    fn apply(&mut self, event: Event) {
        if follows(&event.body) {
            self.events.push(event);
            return;
        }
        match &event.body {
            Body::ContextCompacted(_) if self.whole => {
                self.events.push(event);
                self.undone.clear();
            }
            Body::ContextCompacted(compacted) => {
                let upto = compacted.upto;
                self.events.retain(|kept| kept.seq > upto);
                fit(&mut self.events);
                self.checkpoint = Some(event);
                self.undone.clear();
                self.recalled.clear();
            }
            Body::TurnReverted(reverted) => self.revert(reverted.span()),
            Body::TurnUnreverted(_) => self.unrevert(),
            Body::MessageWithdrawn(withdrawn) => {
                let messages: BTreeSet<Seq> = withdrawn.messages.iter().copied().collect();
                self.events.retain(|kept| {
                    !(messages.contains(&kept.seq) && matches!(kept.body, Body::MessageUser(_)))
                });
            }
            Body::TurnStarted(_) => {
                self.undone.clear();
                self.events.push(event);
            }
            _ => self.events.push(event),
        }
    }
}

/// 收这一种只是照先后接在有效历史后面（[`History::apply`] 的头一句）：不是压缩、撤销、恢复、撤回，也不是清掉放在一边的撤销的
/// `turn.started`。收着时追加的这几种落了盘就并进槽里（施工 LW-36，`history/shelf.rs` 的 `landed`）：放回时照序号接在后面，
/// 和一直没收时收它一样。两处用的是这同一个判法。
fn follows(body: &Body) -> bool {
    !matches!(
        body,
        Body::ContextCompacted(_)
            | Body::TurnReverted(_)
            | Body::TurnUnreverted(_)
            | Body::MessageWithdrawn(_)
            | Body::TurnStarted(_)
    )
}

/// 压缩以后放掉多出来的容量（施工 V-37 上）：一半以上空着、空着的不止 [`SLACK`] 条的，缩到条数的一倍半，往后长先用留着的
/// 那一半。压缩以后一般只剩几十到几百条（V-37 上量的：四万条的大会话载入以后有效历史 1,837 条、容量 2,048 条，手动压缩
/// 以后剩 525 条；自动压缩的真会话剩 23、30 条），容量原来一直照压缩以前的留着。内容、先后不变。
fn fit(events: &mut Vec<Event>) {
    let (len, capacity) = (events.len(), events.capacity());
    if capacity > len * 2 && capacity - len > SLACK {
        events.shrink_to(len + len / 2);
    }
}

/// 一段里的先后，接在 `out` 后面：这一段开头的那条回复，它的工具结果（按调用的先后），然后别的事件（照日志的先后）。段 0
/// 没有开头的回复，照日志的先后。
fn reply_first<'a>(segment: impl Iterator<Item = &'a Event> + Clone, out: &mut Vec<&'a Event>) {
    let Some(reply) = segment
        .clone()
        .find(|event| matches!(event.body, Body::MessageAssistant(_)))
    else {
        out.extend(segment);
        return;
    };
    let result_of_reply = |event: &Event| match &event.body {
        Body::ToolResult(result) if result.call_id.message() == reply.seq => {
            Some(result.call_id.index())
        }
        _ => None,
    };
    out.push(reply);
    let from = out.len();
    out.extend(
        segment
            .clone()
            .filter(|event| result_of_reply(event).is_some()),
    );
    out[from..].sort_by_key(|event| result_of_reply(event));
    out.extend(segment.filter(|event| event.seq != reply.seq && result_of_reply(event).is_none()));
}

/// 去掉工具结果里改了的文件的原文（施工 V-18，`kernel/history.md`「有效历史收事件」第 9 条）：内核不读、不发给模型，留着
/// 就是内存随改动的次数涨。哈希照留。
fn forget_texts(event: &mut Event) {
    if let Body::ToolResult(result) = &mut event.body {
        for effect in &mut result.effects {
            if let crate::event::Effect::FileChanged(changed) = effect {
                changed.before_text = None;
                changed.after_text = None;
            }
        }
    }
}

#[cfg(test)]
mod tests;
