//! 请求在路上：执行器的三种回报怎么收，回复怎么写，出错怎么记（`internal/designs/02-内核.md`
//! 第六节「回复怎么收、回合怎么结束」）。
//!
//! 三种回报都带着这次请求的 `seen`，对不上的是过时的，不理。每次请求都记一条
//! `model.called`，出错的也记（`03-事件模型.md` 第三节「模型调用怎么写」）。结局怎么写在 [`settle`]；回答后面模型编的下一轮
//! 怎么截在 [`forged`]（施工 FT-1）；推给头的那几段怎么算在 [`mod@shown`]（施工 BT-1：只有空白的正文不推）。

mod forged;
mod rethink;
mod settle;
mod shown;
mod targets;

use std::collections::BTreeMap;

use super::Session;
use super::action::Action;
use super::aside::bad_stream;
use super::compaction::Compacting;
use super::input::Input;
use super::spans::{Mark, Spans};
use super::turn::Stage;
use crate::accumulate::{Accumulator, Delta, Kind, blank};
use crate::block::Block;
use crate::event::{
    CallError, CompactionProgress, Cost, EndReason, ErrorClass, ModelDelta, Piece, Transient,
    TransientBody, Usage,
};
use crate::forged::Shells;
use crate::id::{CommandId, ContentHash, DriverFamily, Seq};
use crate::origin::{By, Model};
use crate::request::{Difference, Message, Request};
use crate::time::Timestamp;
use rethink::Rethinking;
use settle::Ending;
pub(super) use settle::Truncation;
use shown::shown;

/// 在路上的一次请求。
#[derive(Debug)]
pub(super) struct Call {
    /// 这次请求看到了第几条为止，也是它的名字。
    pub(super) seen: Seq,
    /// 统一的请求里有几条消息。
    messages: usize,
    /// 请求里每一家驱动的思考块带着它的私有数据的有几块（施工 AN-1）：思考被拒时，这一次真发回过那一家的才去掉重发。
    replayed: BTreeMap<DriverFamily, u64>,
    /// 和这个会话上一次请求比，第一处不同在哪；只是接着加的、前面没有可比的，没有。
    difference: Option<Difference>,
    /// 发出去了没有。
    sent: Option<Sent>,
    /// 第一段增量到的时刻。
    first_token: Option<Timestamp>,
    /// 收到的增量。
    pub(super) accumulator: Accumulator,
    /// 漏进正文的思考认到哪了（施工 THS-2）。
    pub(super) rethinking: Rethinking,
    /// 每一块的起止，照流里的编号（施工 2-3 补）。
    spans: Spans,
    /// 这是压缩的摘要请求：替代到哪、进度（施工 6-2 上）。主请求没有。
    pub(super) compaction: Option<Box<Compacting>>,
    /// 这一次请求里人这一边出现过的外壳（施工 FT-1）：收回复时照它认模型编的下一轮。摘要请求不写回复，是空的。
    shells: Shells,
    /// 驱动在这一次进行中问的、还在等人的确认（施工 ACP-8，`driver_ask.rs`）：这一次一有结局就了结。
    pub(super) asks: Vec<super::driver_ask::Asking>,
    /// 发出去时核心对整份请求的本地估算（施工 CT-2）：记进 `model.called` 的 `estimate`。摘要请求没有。
    pub(super) estimate: Option<u64>,
}

/// 请求发出去时，执行器报来的。
#[derive(Debug)]
struct Sent {
    /// 发出去的时刻，用时从这里算起。
    at: Timestamp,
    /// 发给了哪个端点的哪个模型。
    model: Model,
    /// 驱动编码以后的请求字节的哈希。
    request: ContentHash,
}

impl Call {
    /// 一次刚交给执行器、还没发出去的请求：照第 `seen` 条为止组装的 `request`。
    pub(super) fn new(seen: Seq, request: &Request, difference: Option<Difference>) -> Call {
        Call {
            seen,
            messages: request.messages.len(),
            replayed: replayed(request),
            difference,
            sent: None,
            first_token: None,
            accumulator: Accumulator::default(),
            rethinking: Rethinking::default(),
            spans: Spans::default(),
            compaction: None,
            shells: Shells::default(),
            asks: Vec::new(),
            estimate: None,
        }
    }

    /// 发出去时对整份请求的本地估算（施工 CT-2）。
    pub(super) fn estimating(mut self, estimate: Option<u64>) -> Call {
        self.estimate = estimate;
        self
    }

    /// 这一次请求里人这一边出现过的外壳（施工 FT-1）：主请求交出去之前照请求算好带上。
    pub(super) fn facing(mut self, shells: Shells) -> Call {
        self.shells = shells;
        self
    }

    /// 一段增量都还没到，连思考都没有（施工 4-15 撤掉重发看它）。
    pub(super) fn silent(&self) -> bool {
        self.first_token.is_none()
    }

    /// 这一次是压缩的摘要请求。
    pub(super) fn compacting(mut self, compacting: Compacting) -> Call {
        self.compaction = Some(Box::new(compacting));
        self
    }

    /// 收一段增量，返回要推给头的：主请求的照 [`shown()`] 算，可以是零段到几段；摘要请求推进度，正文以外的不推。还没发出去就来了
    /// 增量、增量对不上，都是出错。
    fn take(&mut self, at: Timestamp, delta: Delta) -> Result<Option<Pushed>, CallError> {
        let Some(model) = self.sent.as_ref().map(|sent| sent.model.clone()) else {
            return Err(bad_stream("请求还没发出去就来了增量"));
        };
        self.first_token.get_or_insert(at);
        let mut pieces = Vec::new();
        let mut progress = None;
        // 漏进正文的思考认出来的，一段拆成几段（施工 THS-2，`rethink.rs`）。
        for delta in self.rethinking.split(&self.accumulator, delta) {
            match self.compaction.as_mut() {
                Some(compacting) => progress = compacting.take(&delta).or(progress),
                None => pieces.extend(shown(&self.accumulator, &delta)),
            }
            let mark = Mark::of(&delta);
            self.accumulator
                .apply(delta)
                .map_err(|error| bad_stream(&error.to_string()))?;
            self.spans.mark(at, mark);
        }
        Ok(match self.compaction {
            Some(_) => progress.map(Pushed::Progress),
            None => Some(Pushed::Deltas {
                by: By::Model(model),
                pieces,
            }),
        })
    }
}

impl Call {
    /// 到目前为止推过的增量，拼好了重推一遍（施工 9-8 八补）：每块先 `start`，思考的字是摘要的再一条标记（施工 THS-1），有字的
    /// 再一段拼好的字，供应商侧工具收到了结果的再一条结果（施工 HT-1），收全了的再 `end`。还没出过字的正文扣着没推过，这里也不带
    /// （施工 BT-1，[`shown()`]）。
    /// 还没发出去的、摘要请求（推的是进度）没有。
    fn so_far(&self) -> Option<(By, Vec<(usize, Piece)>)> {
        let sent = self.sent.as_ref().filter(|_| self.compaction.is_none())?;
        let mut pieces = Vec::new();
        for (index, block) in self.accumulator.so_far().enumerate() {
            if *block.kind == Kind::Text && blank(block.text) {
                continue;
            }
            pieces.push((index, Piece::Start(block.kind.clone())));
            if block.summary {
                pieces.push((index, Piece::Summary));
            }
            if !block.text.is_empty() {
                pieces.push((index, Piece::Text(block.text.to_string())));
            }
            if let Some(outcome) = block.outcome {
                pieces.push((index, Piece::Outcome(outcome.clone())));
            }
            if block.ended {
                pieces.push((index, Piece::End));
            }
        }
        Some((By::Model(sent.model.clone()), pieces))
    }
}

/// 请求里每一家驱动的思考块带着它的私有数据的有几块（施工 AN-1）：驱动只回传带着自己私有数据的思考，这就是这一次发回去的。
fn replayed(request: &Request) -> BTreeMap<DriverFamily, u64> {
    let mut counts = BTreeMap::new();
    for message in &request.messages {
        let Message::Assistant { blocks } = message else {
            continue;
        };
        for block in blocks {
            if let Block::Reasoning(thought) = block
                && let Some(private) = &thought.private
            {
                *counts.entry(private.driver.clone()).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// 要推给头的：主请求的几段增量（第几块、哪一段），和它们的 `by`，那个模型；摘要请求的进度。
enum Pushed {
    Deltas { by: By, pieces: Vec<(usize, Piece)> },
    Progress(CompactionProgress),
}

impl Session {
    /// 请求发出去了：记下什么时候、发给了谁、请求字节的哈希。报两次的，只认第一次。
    pub(super) fn request_sent(
        &mut self,
        at: Timestamp,
        seen: Seq,
        model: Model,
        request: ContentHash,
    ) -> Vec<Action> {
        let Some(call) = self.call(seen) else {
            return Vec::new();
        };
        if call.sent.is_none() {
            call.sent = Some(Sent { at, model, request });
        }
        // 摘要请求的头一条进度交请求时已经推了（VP-2，`compaction.rs` 的 `start_compaction`）。
        Vec::new()
    }

    /// 正在流的那次请求到目前为止的块（施工 9-8 八补，`protocol.md`「补发」第 4 条）：中途订阅的头没见过前面的增量，
    /// 后面的 `{index, text}` 不知道是哪一种块。照原来的形状拼好，一块一块推给它：`model.delta` 的 `start`、拼好的
    /// `text`、收全了的 `end`，时刻是 `at`。没有在流的请求是空的。纯查询，不落盘：会话 actor 订阅时只交给这一个订阅。
    pub fn streaming(&self, at: Timestamp) -> Vec<Transient> {
        let Some(turn) = self.turn.as_ref() else {
            return Vec::new();
        };
        let Stage::Asking(call) = &turn.stage else {
            return Vec::new();
        };
        let Some((by, pieces)) = call.so_far() else {
            return Vec::new();
        };
        pieces
            .into_iter()
            .map(|(index, piece)| Transient {
                at,
                turn: Some(turn.id),
                by: by.clone(),
                cause: turn.cause.clone(),
                body: TransientBody::ModelDelta(ModelDelta {
                    seen: call.seen,
                    index,
                    piece,
                }),
            })
            .collect()
    }

    /// 模型的一段增量：交给累积器，收下了就推给头。出错的，这次请求按出错算，叫执行器
    /// 别再发了。
    pub(super) fn model_delta(&mut self, at: Timestamp, seen: Seq, delta: Delta) -> Vec<Action> {
        let Some(turn) = self.turn.as_mut() else {
            return Vec::new();
        };
        let (id, cause) = (turn.id, turn.cause.clone());
        let Stage::Asking(call) = &mut turn.stage else {
            return Vec::new();
        };
        if call.seen != seen {
            return Vec::new();
        }
        match call.take(at, delta) {
            Ok(None) => Vec::new(),
            Ok(Some(Pushed::Deltas { by, pieces })) => pieces
                .into_iter()
                .map(|(index, piece)| {
                    Action::PushTransient(Transient {
                        at,
                        turn: Some(id),
                        by: by.clone(),
                        cause: cause.clone(),
                        body: TransientBody::ModelDelta(ModelDelta { seen, index, piece }),
                    })
                })
                .collect(),
            Ok(Some(Pushed::Progress(progress))) => vec![Action::PushTransient(Session::progress(
                at,
                Some(id),
                cause,
                progress,
            ))],
            Err(error) => {
                let mut actions = self.model_ended(
                    at,
                    seen,
                    (None, None, None),
                    Some(error),
                    Default::default(),
                    None,
                );
                actions.push(Action::CancelModel { seen });
                actions
            }
        }
    }

    /// 执行器报说完了（[`Input::ModelEnded`]，施工 MD-2 从 `session.rs` 挪来：那边到了行数上限）：拆开交给 [`Session::model_ended`]。
    pub(super) fn model_ended_input(&mut self, input: Input) -> Vec<Action> {
        let Input::ModelEnded {
            at,
            seen,
            usage,
            cost,
            error,
            wait_ms,
            excess,
            failover,
            sent,
            bound,
        } = input
        else {
            return Vec::new();
        };
        let said = super::retry::Said {
            wait_ms,
            failover,
            bound,
        };
        self.model_ended(at, seen, (usage, cost, sent), error, said, excess)
    }

    /// 模型说完了：正常说完的写成回复；出错的，收到的半截也写成回复，只留思考和正文（施工 3-5 下）。
    /// 都记一条 `model.called`。出了可以重试的错（端口说换了端点的也算，施工 8-9），等着再来（`retry.rs`）；不能重试的，
    /// 结束回合；回复里没有工具调用的，结束回合；有工具调用的，接着调工具。
    pub(super) fn model_ended(
        &mut self,
        at: Timestamp,
        seen: Seq,
        (usage, cost, wire): (Option<Usage>, Option<Cost>, Option<ContentHash>),
        error: Option<CallError>,
        mut said: super::retry::Said,
        excess: Option<u64>,
    ) -> Vec<Action> {
        let Some((call, cause)) = self.take_call(seen) else {
            return Vec::new();
        };
        let compacting = call.compaction.is_some();
        let cost = cost.map(Box::new);
        let settled = self.settle(
            at,
            call,
            cause.clone(),
            Ending::Said {
                usage,
                cost,
                error,
                wire,
                bound: said.bound.take(),
            },
        );
        let mut events = settled.events;
        if let Some(error) = settled.error {
            // 发回去的思考被拒、记下了不再回传（施工 AN-1）：不等、不数，落了盘照有效历史再组装、再发一次。
            if settled.dropped {
                self.resend_unthought(settled.compaction.as_deref());
                events.extend(self.refresh_facts(at));
                return vec![Action::Append(events)];
            }
            // 摘要请求自己超长：截掉最老的几组，落了盘再发（施工 6-6 中，`shorten.rs`）。
            if error.class == ErrorClass::ContextTooLong
                && settled
                    .compaction
                    .as_deref()
                    .is_some_and(|compacting| self.shorten(compacting, excess))
            {
                // 和到点再来一样，发之前这一轮切过的权限、环境照查一遍。
                events.extend(self.refresh_facts(at));
                return vec![Action::Append(events)];
            }
            // fork 式的摘要回复里调了工具：改走隔离式，落了盘再发（施工 6-6 下）。
            if settled.isolating
                && settled
                    .compaction
                    .as_deref()
                    .is_some_and(|compacting| self.isolate(compacting))
            {
                events.extend(self.refresh_facts(at));
                return vec![Action::Append(events)];
            }
            // 主请求报超长：被动压缩，一个字都没收到的落了盘先压再重发；别的照出错结束（施工 6-7，`overflow.rs`）。
            if error.class == ErrorClass::ContextTooLong && !compacting {
                let replied = settled.reply.is_some();
                match self.overflow(at, cause.clone(), replied) {
                    None => events.extend(self.refresh_facts(at)),
                    Some(before) => {
                        events.extend(before);
                        events.extend(self.finish_turn(at, By::Kernel, cause, EndReason::Error));
                    }
                }
                return vec![Action::Append(events)];
            }
            let put_off = said.put_off();
            if let Some(retrying) = self.retry_wait(&error, said, settled.compaction.as_deref()) {
                // 再来的是摘要请求，不标「下一次是重试」：它后面那一次主请求照常算一步。被动压缩的摘要请求连压什么也记回去，
                // 到点了照它再压（施工 6-7）：它不看压缩线。截到哪、截了几次、是不是隔离式也记回去，照它再发（施工 6-6 补）。
                let compaction = settled.compaction.as_deref();
                let passive = compaction.and_then(super::shorten::passive);
                let again = compaction.map(super::shorten::as_before);
                if let Some(turn) = self.turn.as_mut() {
                    turn.retrying |= !compacting;
                    turn.passive = passive.map(super::overflow::Passive::Again);
                    turn.again = again.or(turn.again);
                }
                let cut = settled.reply.is_some();
                return self.wait_to_retry(at, seen, cause, events, cut, error, retrying);
            }
            // 摘要请求不再来了，是一次压缩失败：连着数到了次数，暂停排在 `turn.ended` 前面（施工 6-6 上）；手动的不数。
            if let Some(compacting) = settled.compaction.as_deref() {
                // 光换清单省得下的就换，这一轮接着干，不出错结束（施工 CT-6）。
                if self.outline_instead(compacting.due(), !put_off) {
                    events.extend(self.refresh_facts(at));
                    return vec![Action::Append(events)];
                }
                events.extend(self.after_failure(at, cause.clone(), Some(compacting.trigger())));
            }
            events.extend(self.finish_turn(at, By::Kernel, cause, EndReason::Error));
            return vec![Action::Append(events)];
        }
        // 摘要请求说完了不清零：重试次数和这一步的主请求合用一个计数（施工 6-2 下）。
        if let Some(summarized) = settled.summary {
            let (compacted, done) = self.compacted(at, summarized, cause);
            events.extend(compacted);
            let mut actions = vec![Action::Append(events)];
            actions.extend(done.map(Action::PushTransient));
            return actions;
        }
        if let Some(truncation) = settled.truncated {
            return self.truncated(at, cause, events, truncation);
        }
        if let Some(turn) = self.turn.as_mut() {
            turn.answered();
        }
        match settled.reply {
            Some(reply) if !settled.calls.is_empty() => {
                events.extend(self.start_tools(at, reply, settled.calls, cause));
            }
            _ => events.extend(self.finish_turn(at, By::Kernel, cause, EndReason::Completed)),
        }
        vec![Action::Append(events)]
    }

    /// 在路上、名字是 `seen` 的那次请求。
    pub(super) fn call(&mut self, seen: Seq) -> Option<&mut Call> {
        match &mut self.turn.as_mut()?.stage {
            Stage::Asking(call) if call.seen == seen => Some(call),
            _ => None,
        }
    }

    /// 取走在路上、名字是 `seen` 的那次请求，连同回合的 `cause`。取走以后回合在收拾：
    /// 说完了的请求，要么结束回合，要么接着调工具。
    fn take_call(&mut self, seen: Seq) -> Option<(Call, Option<CommandId>)> {
        self.call(seen)?;
        let turn = self.turn.as_mut()?;
        match std::mem::replace(&mut turn.stage, Stage::Settling) {
            Stage::Asking(call) => Some((*call, turn.cause.clone())),
            _ => None,
        }
    }
}
