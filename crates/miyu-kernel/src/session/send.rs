//! 发一条消息（`internal/blueprint/kernel/session.md`「发一条消息」；施工 8-10 从 `session.rs` 挪出来，那边放不下了）：
//! 空的拒绝；别处来的照回报的规矩到（`messages.rs`）；空闲时记下、同一批开一个回合，回合进行中记下、排进队。场所里旁听的
//! 只记下（施工 O-13 上）。`events.append` 记的也在这里：不带回合编号，不开回合。

use super::action::{Action, Reason};
use super::{Appended, Session, rejected};
use crate::block::Block;
use crate::event::{Body, MessageUser, TypedCommand, VenueMessage};
use crate::id::CommandId;
use crate::origin::By;
use crate::time::Timestamp;

/// 一句话：内容块、场所的东西、斜杠命令、是不是人打的命令。
type Said = (Vec<Block>, Option<VenueMessage>, Option<TypedCommand>, bool);

impl Session {
    /// 发一条消息：一块内容都没有、也没带场所的东西（交了原图的不算，施工 O-35）、也不是戳一戳（施工 VP-1）的拒绝，`empty_message`。别处来的（子代理的留言，施工 7-7；别的 harness 发来的话，
    /// 施工 7-10；别的会话发来的话，施工 C-2）照回报的规矩到。空闲时追加 `message.user`、同一批开一个回合；回合进行中
    /// 追加、带上这个回合、排进队，这一步里在等人的调用作废，在路上的请求一个字都还没回的撤掉重发（施工 4-15），急着插话的
    /// 再跳过还没跑的，叫停的 `CancelTool`、`CancelModel` 排在 `Append` 后面。
    pub(super) fn send(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        (blocks, venue, command): (Vec<Block>, Option<Box<VenueMessage>>, Option<TypedCommand>),
        urgent: bool,
    ) -> Vec<Action> {
        let venue = venue.map(|venue| *venue);
        self.send_as(id, by, at, (blocks, venue, command, false), urgent)
    }

    /// 人打的一条命令（施工 SH-1 上，`shell.rs`）：不是人说的拒绝 `shell_not_allowed`；空的 `empty_message`；别的照发一条消息，
    /// 记成写了 `shell` 的 `message.user`。
    pub(super) fn send_shell(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        text: String,
        urgent: bool,
    ) -> Vec<Action> {
        if !matches!(by, By::Person(_)) {
            return vec![rejected(id, Reason::ShellNotAllowed)];
        }
        if text.trim().is_empty() {
            return vec![rejected(id, Reason::EmptyMessage)];
        }
        let blocks = vec![Block::Text(crate::block::Text::new(text))];
        self.send_as(id, by, at, (blocks, None, None, true), urgent)
    }

    /// 同 [`Self::send`]，第四格是写不写 `shell`。
    fn send_as(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        (blocks, venue, command, shell): Said,
        urgent: bool,
    ) -> Vec<Action> {
        // 只有带的东西（图、表情、文件）、没有字的场所消息照样收（施工 O-13 补）：内容块和带的东西都没有才是空的。交了原图的
        // （`shown`）不算（施工 O-35）：原图该在内容块里，O-35 起造的私聊会话写记号时跳过它们。
        // 戳一戳（施工 VP-1）本身就是内容：桥交进来的是一条空消息。
        let unshown =
            |venue: &VenueMessage| venue.poke || venue.media.iter().any(|item| !item.shown);
        if blocks.is_empty() && !venue.as_ref().is_some_and(unshown) {
            return vec![rejected(id, Reason::EmptyMessage)];
        }
        if let Some(waker) = self.elsewhere(&by) {
            return self.elsewhere_says(id, by, at, (blocks, command), waker);
        }
        let ambient = self.overheard(&by, venue.as_ref());
        let body = Body::MessageUser(Box::new(MessageUser {
            blocks,
            venue,
            command,
            shell,
        }));
        if ambient {
            // 旁听的：只记下，不开回合，回合进行中也不排进这一轮（施工 O-13 上）。
            let message = self.record_outside(at, by, Some(id.clone()), body);
            self.accept(id, vec![message.seq]);
            return vec![Action::Append(vec![message])];
        }
        let message = self.record(at, by.clone(), Some(id.clone()), body);
        self.accept(id.clone(), vec![message.seq]);
        let trigger = message.seq;
        let mut events = vec![message];
        let mut stops = Vec::new();
        if self.turn.is_none() {
            events.extend(self.open_turn(at, trigger, Some(id)));
        } else {
            self.enqueue(trigger, id.clone());
            let (voided, stopped) = self.void_waiting(at, &by, &id);
            events.extend(voided);
            stops = stopped;
            // 在路上的请求一个字都还没回的，撤掉带上它重发（施工 4-15，`supersede.rs`）。
            if let Some((superseded, cancel)) = self.supersede(at, &id) {
                events.extend(superseded);
                stops.push(cancel);
            }
            if urgent {
                events.extend(self.interject(at, by, id));
            }
        }
        let mut actions = vec![Action::Append(events)];
        actions.extend(stops);
        actions
    }

    /// 场所里旁听的一句（施工 O-13 上）：带 `venue.ambient`，发的又不是别处（子代理、别的 harness、别的会话、定时）：别处来的
    /// 照回报的规矩到，不算旁听。[`Self::send_as`] 照它只记下；收成了槽的会话照它判这一句不看历史、不用先放回（施工 LW-36，
    /// `shelve.rs` 的 `needs_history`），两处是同一个判法。
    pub(super) fn overheard(&self, by: &By, venue: Option<&VenueMessage>) -> bool {
        venue.is_some_and(|venue| venue.ambient) && self.elsewhere(by).is_none()
    }

    /// `events.append`（施工 O-13 上）：记一条不带回合编号的事件，任何时候都收，不开回合、不打断。
    pub(super) fn append(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        event: Appended,
    ) -> Vec<Action> {
        let event = self.record_outside(at, by, Some(id.clone()), event.into_body());
        self.accept(id, vec![event.seq]);
        vec![Action::Append(vec![event])]
    }
}
