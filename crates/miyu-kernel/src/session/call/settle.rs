//! 一次请求有了结局（施工 4-15 从 `call.rs` 挪出来，那边放不下了）：该写的回复写上，记一条 `model.called`。说完了、
//! 出错的由 `call.rs` 收，被打断的由 `interrupt.rs` 收，撤掉重发的由 `supersede.rs` 收。

use super::Call;
use crate::accumulate::{blank, renumber_hosted};
use crate::block::{Block, ToolCall};
use crate::event::{
    Body, CallError, CallResult, Cost, ErrorClass, Event, FirstDifference, MessageAssistant,
    ModelCalled, Purpose, ThinkingDropped, Usage,
};
use crate::id::{CommandId, ContentHash, DriverFamily, Seq};
use crate::origin::By;
use crate::session::Session;
use crate::session::aside::bad_stream;
use crate::session::compaction::{Compacting, Gist};
use crate::session::spans::millis;
use crate::session::summary::{Summarized, called_tool};
use crate::time::Timestamp;

/// 一次请求的结局。
pub(super) enum Ending {
    /// 执行器报说完了：正常说完的带用量（和金额，装在盒子里：照 `model.called` 的那一格），出错的带分类和原话。
    Said {
        usage: Option<Usage>,
        cost: Option<Box<Cost>>,
        error: Option<CallError>,
        /// 真发出去的字节的哈希（施工 MD-2）：扩展驱动报的。
        wire: Option<ContentHash>,
        /// 发回去的思考被这一家驱动的供应商拒了（施工 AN-1）。
        bound: Option<DriverFamily>,
    },
    /// 被人打断。
    CutOff,
    /// 排队的消息到了、一个字都还没回，撤掉重发（施工 4-15）。
    Superseded,
}

/// 一次请求收拾完：追加的事件、写成的回复是第几条、回复里的调用、出错的分类和原话；摘要请求取到的摘要和它替代到
/// 哪。
pub(super) struct Settled {
    pub(super) events: Vec<Event>,
    pub(super) reply: Option<Seq>,
    pub(super) calls: Vec<ToolCall>,
    pub(super) error: Option<CallError>,
    pub(super) summary: Option<Summarized>,
    /// 摘要请求多记的，交回来：报了超长的照它截短再发（施工 6-6 中）。
    pub(super) compaction: Option<Box<Compacting>>,
    /// 摘要回复里调了工具、要改走隔离式（施工 6-6 下）。
    pub(super) isolating: bool,
    /// 主请求照常说完，回复却写到了输出上限（施工 3-10，`truncated.rs`）：怎么接着。
    pub(super) truncated: Option<Truncation>,
    /// 发回去的思考被拒、这一次真发回过，`model.called` 记下了不再回传（施工 AN-1）：去掉它们重发一次。
    pub(super) dropped: bool,
}

/// 写到输出上限的回复怎么接着（施工 3-10）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Truncation {
    /// 只截在正文里：照被打断的回复接着写（`reply_cut`）。
    Text,
    /// 截掉了工具调用，或者什么正文都没写出来：调用一个都不派，告诉她拆小了接着做（`output_limit`）。
    Work,
}

impl Session {
    /// 打断在路上的请求：收到的半截照累积器留下，不是空的写成回复，多写一格被打断；
    /// 记一条结果是被打断的 `model.called`。返回追加的事件和半截回复里留下的调用。
    pub(in crate::session) fn cut_off(
        &mut self,
        at: Timestamp,
        call: Call,
        cause: Option<CommandId>,
    ) -> (Vec<Event>, Vec<ToolCall>) {
        let settled = self.settle(at, call, cause, Ending::CutOff);
        (settled.events, settled.calls)
    }

    /// 撤掉一个字都还没回的请求（施工 4-15，`supersede.rs`）：记一条结果是撤掉重发的 `model.called`，返回它。
    pub(in crate::session) fn superseded(
        &mut self,
        at: Timestamp,
        call: Call,
        cause: Option<CommandId>,
    ) -> Vec<Event> {
        self.settle(at, call, cause, Ending::Superseded).events
    }

    /// 这次请求有了结局：该写的回复写上，记一条 `model.called`。
    pub(super) fn settle(
        &mut self,
        at: Timestamp,
        call: Call,
        cause: Option<CommandId>,
        ending: Ending,
    ) -> Settled {
        let Call {
            seen,
            messages,
            replayed,
            difference,
            sent,
            first_token,
            accumulator,
            rethinking: _,
            spans,
            compaction,
            shells,
            asks,
            estimate,
        } = call;
        let (usage, cost, mut error, stopped, wire, bound) = match ending {
            Ending::Said {
                usage,
                cost,
                error,
                wire,
                bound,
            } => (usage, cost, error, None, wire, bound),
            Ending::CutOff => (None, None, None, Some(CallResult::Interrupted), None, None),
            Ending::Superseded => (None, None, None, Some(CallResult::Superseded), None, None),
        };
        let cut = stopped.is_some();
        let limited = accumulator.truncated();
        let mut truncated = None;
        // 还在等人的驱动的确认先了结（施工 ACP-8）：这一次没了，问的那一头没人等了。
        let mut events = self.settle_asks(at, asks, cause.as_ref());
        let mut reply = None;
        let mut calls = Vec::new();
        let mut summary = None;
        let mut isolating = false;
        let mut times = None;
        let mut forged = Vec::new();
        match &sent {
            None if !cut && error.is_none() => {
                error = Some(bad_stream("请求还没发出去就说完了"));
            }
            // 摘要请求不写回复，说完了的取出摘要（施工 6-2 上）。
            Some(_) if compaction.is_some() => {
                if !cut && error.is_none() {
                    let blocks = accumulator.finish(self.ledger.next_seq());
                    let isolates = compaction
                        .as_deref()
                        .is_some_and(|compacting| self.can_isolate(compacting));
                    match self.summary_of(&blocks, isolates) {
                        Ok(text) => summary = Some(text),
                        Err(bad) => {
                            isolating = isolates && called_tool(&blocks);
                            error = Some(bad);
                        }
                    }
                }
            }
            Some(sent) => {
                let seq = self.ledger.next_seq();
                // 出错断了的，照打断的规矩留下半截，工具调用一个不留：没收全的执行不了，收全了的
                // 也不派，回复没说完（02 第六节「回复怎么收」第 4 条）。
                let failed = error.is_some();
                // 照常说完、写到了输出上限的（施工 3-10）：同样一个调用都不派，最后一个只有半截参数，前面的是一整件事的
                // 前半。
                let short = limited && !cut && !failed;
                let mut numbered = accumulator.numbered(seq, !cut && !failed);
                // 只有空白的正文当它不存在（施工 BT-1）：不落盘、不算说了话，整条回复只剩它的照空回复算。推给头时已经扣着没推
                // （`shown.rs`）。
                numbered
                    .retain(|(_, block)| !matches!(block, Block::Text(text) if blank(&text.text)));
                // 回答后面模型编的下一轮截掉，整块都是编的不留（施工 FT-1，`forged.rs`）：下面照截过的算。
                forged = self.cut_forged(&shells, &mut numbered);
                let calling = numbered
                    .iter()
                    .any(|(_, block)| matches!(block, Block::ToolCall(_)));
                if failed || short {
                    numbered.retain(|(_, block)| !matches!(block, Block::ToolCall(_)));
                    // 供应商侧工具不丢（施工 HT-1）：它的编号接在工具调用后面，工具调用丢了要重排。
                    renumber_hosted(seq, &mut numbered);
                }
                let said = numbered
                    .iter()
                    .any(|(_, block)| matches!(block, Block::Text(_)));
                truncated = short.then_some(if said && !calling {
                    Truncation::Text
                } else {
                    Truncation::Work
                });
                let (kept, blocks): (Vec<usize>, Vec<Block>) = numbered.into_iter().unzip();
                if blocks.is_empty() {
                    if !cut && !failed && !short {
                        error = Some(CallError {
                            class: ErrorClass::EmptyReply,
                            message: "回复里一个块都没有".to_string(),
                            status: None,
                            retry_after_ms: None,
                        });
                    }
                } else {
                    calls = blocks
                        .iter()
                        .filter_map(|block| match block {
                            Block::ToolCall(call) => Some(call.clone()),
                            _ => None,
                        })
                        .collect();
                    let body = MessageAssistant {
                        tool_targets: self.tool_targets(&calls),
                        blocks,
                        seen,
                        interrupted: cut || failed || short,
                        indexes: MessageAssistant::indexes_for(&kept),
                    };
                    let by = By::Model(sent.model.clone());
                    events.push(self.record(at, by, cause.clone(), Body::MessageAssistant(body)));
                    reply = Some(seq);
                    times = Some(spans.of(sent.at, kept));
                }
            }
            None => {}
        }
        // 思考被拒（施工 AN-1）：发出去了、出了错、没写成回复，这一次真发回过那一家的思考块的，才记下不再回传。
        let dropped = bound
            .filter(|_| sent.is_some() && error.is_some() && reply.is_none())
            .and_then(|driver| {
                let blocks = *replayed.get(&driver)?;
                Some(ThinkingDropped { driver, blocks })
            });
        let result = match stopped {
            Some(result) => result,
            None if error.is_some() => CallResult::Error,
            None => CallResult::Ok,
        };
        // 主请求说完了：它带着的消息算回答过了（施工 4-15 补）；出错、打断、撤掉的照旧欠着。
        if result == CallResult::Ok
            && compaction.is_none()
            && let Some(turn) = self.turn.as_mut()
        {
            turn.heard.clear();
        }
        let called = ModelCalled {
            seen,
            endpoint: sent.as_ref().map(|sent| sent.model.endpoint.clone()),
            model: sent.as_ref().map(|sent| sent.model.model.clone()),
            request: sent.as_ref().map(|sent| sent.request.clone()),
            sent: wire,
            messages: messages as u64,
            // 没发出去的不记：没有真值和它配对。
            estimate: estimate.filter(|_| sent.is_some()),
            first_difference: difference
                .map(|difference| Box::new(FirstDifference::from(difference))),
            usage,
            cost,
            first_token_ms: sent
                .as_ref()
                .zip(first_token)
                .map(|(sent, first)| millis(sent.at, first)),
            duration_ms: sent.as_ref().map(|sent| millis(sent.at, at)),
            blocks: times,
            result,
            error: error.clone(),
            compaction: compaction
                .as_ref()
                .map(|compacting| compacting.trigger().clone()),
            // 整理会话的主请求记成记忆的用途（施工 D-1 上）：照会话记用量时分得出。
            purpose: self.dream.then_some(Purpose::Memory),
            truncated: limited,
            fell_back: false,
            cut: forged,
            thinking_dropped: dropped.map(Box::new),
        };
        let summary = summary
            .zip(compaction.as_ref())
            .map(|(summary, compacting)| {
                let (paths, reread) = compacting.rebuild_inputs();
                Summarized {
                    upto: compacting.upto(),
                    trigger: compacting.trigger().clone(),
                    instructions: compacting.instructions(),
                    refills: compacting.refills(),
                    cut: compacting.shortened().0,
                    gist: Gist::Summary(summary),
                    before: compacting.before(),
                    usage: called.usage,
                    duration_ms: called.duration_ms,
                    paths,
                    reread,
                    prepared: false,
                    truncated: Some(compacting.groups()).filter(|groups| *groups > 0),
                }
            });
        let dropped = called.thinking_dropped.is_some();
        events.push(self.record(at, By::Kernel, cause, Body::ModelCalled(Box::new(called))));
        Settled {
            events,
            reply,
            calls,
            error,
            summary,
            compaction,
            isolating,
            truncated,
            dropped,
        }
    }
}
