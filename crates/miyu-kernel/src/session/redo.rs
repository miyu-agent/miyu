//! 重做最后一轮（`internal/blueprint/kernel/history.md`「重做」，施工 4-7 再补；2026-09-30 项目主人定：核心一个命令，只重做
//! 最后一轮）：撤掉它，把开它的那几句人的话原样再发一次（开这一轮的那一句也可以换掉字、换掉附件），开新的一轮。
//!
//! 一个命令做完，不会撤成了、没发出去：撤销那一半照撤销的规矩走（撤掉压缩时读回日志，`revert.rs`），撤销记下的那一批里
//! 接着重发、开新的一轮。文件不改回（施工 U-1）。重发的是撤销照「拿走什么」拿走的人的话里，不带那一轮编号的
//! 几句：排着接过来的，和开这一轮的那一句。新的一轮开了，撤销就恢复不了。
//!
//! 最后一轮不是人说的话开的（回报叫醒的、另一个会话的话开的、手动压缩、清空单开的、重启以后接着干的），或者一轮都
//! 没有：拒绝，`not_redoable`，一个原因码管两种。换过的那一句一块都不剩：拒绝，`empty_message`。
//!
//! 和撤销一样撤到你最近说的那一句（施工 UN-2，`revert.rs`、`history/point.rs`）：最后一轮里你中途说的、她听到了的最近一句
//! 在的，只撤那一截，重发跟着撤的那几句（最后一句照 `text`、`attachments` 换），由最后一句开新的一轮。

use super::action::{Action, Reason};
use super::{Session, rejected};
use crate::block::Block;
use crate::event::{Body, Event, MessageUser, said_by_the_person};
use crate::history::Point;
use crate::id::{CommandId, Seq, TurnId};
use crate::origin::By;
use crate::time::Timestamp;

/// 重做的撤销记下以后要做的：撤的是哪一轮、开这一轮的那一句换成什么。撤销那一半在读回日志的时候，它跟着那一段等着
/// （`revert.rs` 的 `ReadingBack`）。
#[derive(Debug)]
pub(super) struct Redo {
    /// 撤的是哪一轮：最后一轮。
    pub(super) turn: TurnId,
    /// 开这一轮的那一句里的字换成的块；`None` 是照原来的。
    text: Option<Vec<Block>>,
    /// 开这一轮的那一句里的附件换成的块；`None` 是照原来的。
    attachments: Option<Vec<Block>>,
    /// 只撤一截的（施工 UN-2）：重发跟着撤的那几句，换的是最后一句。
    pub(super) point: Option<Point>,
}

/// 开回合 `turn` 的那一句，照有效历史看。
pub(super) enum Opener<'a> {
    /// 人亲口说的 `message.user`：能重做。
    Person(&'a Event),
    /// 没有触发，或者触发的不是人说的话：不能重做。
    Not,
    /// 那一轮的开头、触发的那一条不在这里面（压缩掉了）：说不准。
    Unknown,
}

impl Redo {
    /// 这一次重做能不能照 `events`（照序号排好的有效历史）做：能的没有，不能的交回原因码。开这一轮的那一句不是人说的话、
    /// 说不准的，`not_redoable`；换过以后一块都不剩的，`empty_message`。
    pub(super) fn refusal(&self, events: &[Event]) -> Option<Reason> {
        match self.opener(events) {
            Opener::Person(event) if self.edited(said(event)).is_empty() => {
                Some(Reason::EmptyMessage)
            }
            Opener::Person(_) => None,
            Opener::Not | Opener::Unknown => Some(Reason::NotRedoable),
        }
    }

    /// 开这一句换过的样子：字照 `text` 换（没有的照原来的文字块），附件照 `attachments` 换（没有的照原来文字以外的块），
    /// 字在前、附件在后，和 `session.send` 写的一样。两样都没换的，原来那一句原样。
    fn edited(&self, original: &[Block]) -> Vec<Block> {
        if self.text.is_none() && self.attachments.is_none() {
            return original.to_vec();
        }
        let text = |block: &&Block| matches!(block, Block::Text(_));
        let words = match &self.text {
            Some(text) => text.clone(),
            None => original.iter().filter(text).cloned().collect(),
        };
        let attached = match &self.attachments {
            Some(attachments) => attachments.clone(),
            None => original
                .iter()
                .filter(|block| !text(block))
                .cloned()
                .collect(),
        };
        words.into_iter().chain(attached).collect()
    }
}

impl Redo {
    /// 换的那一句：只撤一截的是跟着撤的最后一句，不然是开这一轮的那一句（施工 UN-2）。
    fn opener<'a>(&self, events: &'a [Event]) -> Opener<'a> {
        let Some(point) = &self.point else {
            return opener(events, self.turn);
        };
        let last = point.messages.last().and_then(|seq| {
            events
                .binary_search_by_key(seq, |event| event.seq)
                .ok()
                .map(|k| &events[k])
        });
        match last {
            Some(event) if said_by_the_person(event) => Opener::Person(event),
            Some(_) => Opener::Not,
            None => Opener::Unknown,
        }
    }

    /// 撤掉拿走的里面要重发的那一句：只撤一截的是跟着撤的那几句，不然是不带那一轮编号的人话（排着接过来的、开这一轮的）。
    fn resent(&self, event: &Event) -> bool {
        match &self.point {
            Some(point) => point.messages.contains(&event.seq),
            None => event.turn != Some(self.turn),
        }
    }

    /// 由哪一句开新的一轮：只撤一截的是跟着撤的最后一句，不然是原来开这一轮的那一句。
    fn opens(&self, trigger: Option<Seq>) -> Option<Seq> {
        match &self.point {
            Some(point) => point.messages.last().copied(),
            None => trigger,
        }
    }
}

impl Session {
    /// 重做最后一轮。有回合在进行的，`turn_running`；一轮都没有、最后一轮不是人说的话开的，`not_redoable`；换过的那一句
    /// 一块都不剩的，`empty_message`：都当场拒绝，什么都不记。
    ///
    /// 能不能重做照有效历史看：不用读回的当场判。那一轮中途压过的，撤它反正要读回日志，读回来再找最近那一句、再判
    /// （[`Session::read_back`]，施工 UN-2）。撤销照撤销的规矩记，`turns` 只有这一轮、`by` 是重做的人、`cause`
    /// 是这个命令；重发和新的一轮跟在撤销后面（[`Session::resend`]）。
    pub(super) fn redo(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        text: Option<Vec<Block>>,
        attachments: Option<Vec<Block>>,
    ) -> Vec<Action> {
        if self.turn.is_some() {
            return vec![rejected(id, Reason::TurnRunning)];
        }
        let Some(turn) = self.ledger.last_turn() else {
            return vec![rejected(id, Reason::NotRedoable)];
        };
        let back = self.ledger.read_back_from(turn);
        // 要读回的，读回来再找最近那一句（施工 UN-2）：这一轮的检查点替代掉了前面一段。
        let point = match back {
            Some(_) => None,
            None => self.history.point(turn),
        };
        let redo = Redo {
            turn,
            text,
            attachments,
            point,
        };
        match (redo.refusal(self.history.events()), back) {
            // 要读回的一律读回来再判（施工 UN-2）：读回来才找得到最近那一句。开头、触发的那一条不在有效历史里，又不用读回：
            // 照账本不会有，当作重做不了，不猜。
            (_, Some(from)) => self.read_back_first(id, by, (vec![turn], true), from, Some(redo)),
            (Some(reason), None) => vec![rejected(id, reason)],
            (None, None) => {
                let revert = super::revert::undoing(vec![turn], redo.point.clone());
                self.reverted(id, by, at, revert, Some(redo))
            }
        }
    }

    /// 重做的撤销记下了：把撤掉的那几句人的话照先后再发一次，开这一轮的那一句照交来的
    /// 换过（[`Redo::edited`]），由它的新的那一条开新的一轮。交回追加的事件：重发的几句，新的一轮的开头那一批。
    ///
    /// 重发的是最近一次撤销拿走的人亲口说的 `message.user`，除了带着那一轮编号的（那一轮中途来的话，撤掉的那一轮的
    /// 第一次请求没听到过它们）：排着接过来的几句和开这一轮的那一句（`history.md`「拿走什么」）。内容块、`by` 照原来的，
    /// 附件跟着；`cause` 是这个命令，空闲时追加，不带回合编号。
    pub(super) fn resend(&mut self, at: Timestamp, id: &CommandId, redo: Redo) -> Vec<Event> {
        let undone = self.history.last_undone();
        let trigger = undone.iter().find_map(|event| match &event.body {
            Body::TurnStarted(started) if event.seq == redo.turn.started() => started.trigger,
            _ => None,
        });
        let said: Vec<(Seq, By, MessageUser)> = undone
            .iter()
            .filter(|event| redo.resent(event))
            .filter_map(|event| match &event.body {
                Body::MessageUser(message) if said_by_the_person(event) => {
                    Some((event.seq, event.by.clone(), (**message).clone()))
                }
                _ => None,
            })
            .collect();
        let trigger = redo.opens(trigger);
        let mut events = Vec::new();
        let mut opener = None;
        for (seq, by, message) in said {
            let opens = Some(seq) == trigger;
            let blocks = match opens {
                true => redo.edited(&message.blocks),
                false => message.blocks,
            };
            // 斜杠命令模板展开成的那一句（施工 X-14 上）：照原样重发的还是那条命令；换了字的照写的字发，不再是命令。
            let command = message.command.filter(|_| !(opens && redo.text.is_some()));
            // 人打的命令（施工 SH-1 上）照样是命令：重发的这一轮听到它时再跑一次。
            let body = Body::MessageUser(Box::new(MessageUser {
                blocks,
                venue: None,
                command,
                shell: message.shell,
            }));
            let message = self.record(at, by, Some(id.clone()), body);
            if opens {
                opener = Some(message.seq);
            }
            events.push(message);
        }
        // 开这一轮的那一句一定在拿走的里面（能不能重做就是照它判的），也一定排在最后。
        if let Some(opener) = opener {
            events.extend(self.open_turn(at, opener, Some(id.clone())));
        }
        events
    }
}

/// 开回合 `turn` 的那一句，照 `events`（照序号排好的有效历史）看：它的 `turn.started` 有触发，触发的那一条是人亲口说的
/// `message.user`（`by` 是主人）的，交回那一条。开头、触发的那一条不在 `events` 里的（压缩掉了），说不准。
pub(super) fn opener(events: &[Event], turn: TurnId) -> Opener<'_> {
    let find = |seq: Seq| {
        events
            .binary_search_by_key(&seq, |event| event.seq)
            .ok()
            .map(|k| &events[k])
    };
    let Some(started) = find(turn.started()) else {
        return Opener::Unknown;
    };
    let Body::TurnStarted(started) = &started.body else {
        return Opener::Not;
    };
    let Some(trigger) = started.trigger else {
        return Opener::Not;
    };
    match find(trigger) {
        None => Opener::Unknown,
        Some(event) if said_by_the_person(event) => Opener::Person(event),
        Some(_) => Opener::Not,
    }
}

/// 一条 `message.user` 的内容块；别的没有。
fn said(event: &Event) -> &[Block] {
    match &event.body {
        Body::MessageUser(message) => &message.blocks,
        _ => &[],
    }
}
