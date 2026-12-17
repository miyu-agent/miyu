//! 场所会话的两样（施工 RT-1）：旁听记下一句、照记下的几条开一轮（`session.respond`），可以带接在最末尾的那一句。群里指定的人
//! 说的一句、带桥交的几块事实开一轮（施工 FT-1：照线上的样子造一次群聊的请求）。

use super::Stage;
use super::stage::text;
use crate::event::{Body, ContextInjected, VenueMessage};
use crate::id::{CommandId, Seq};
use crate::origin::By;
use crate::session::{Appended, Command, ExtEvent};

impl Stage {
    /// 旁听记下一句（不开回合），交回它的序号。
    ///
    /// # Panics
    ///
    /// 内核没记成 `message.user`。
    pub fn overhear(&mut self, words: &str) -> Seq {
        let venue = VenueMessage {
            msg: format!("venue-{}", self.log().len()),
            ..VenueMessage::default()
        };
        self.overhear_from(self.by.clone(), venue, words)
    }

    /// `by` 说的一句旁听记下（不开回合），平台的那几格照 `venue`（旁听这一格这里写上），交回它的序号（施工 FT-1）。
    ///
    /// # Panics
    ///
    /// 内核没记成 `message.user`。
    pub fn overhear_from(&mut self, by: By, venue: VenueMessage, words: &str) -> Seq {
        self.command_as(
            by,
            Command::Send {
                blocks: text(words),
                urgent: false,
                venue: Some(Box::new(VenueMessage {
                    ambient: true,
                    ..venue
                })),
            },
        );
        self.log()
            .iter()
            .rev()
            .find(|event| matches!(event.body, Body::MessageUser(_)))
            .map(|event| event.seq)
            .unwrap_or_else(|| panic!("旁听的那一句没记成 message.user"))
    }

    /// 桥用 `events.append` 记一条扩展自己的事件（种类 `kind`，不渲染、不开回合），交回它的序号（施工 LW-36）。
    ///
    /// # Panics
    ///
    /// `kind` 不是 `ext.` 开头、不合种类的写法；内核没记下。
    pub fn bridge(&mut self, kind: &str) -> Seq {
        let event = ExtEvent::new(kind, serde_json::json!({"to": [1]}))
            .unwrap_or_else(|| panic!("{kind} 不是扩展的种类"));
        self.command(Command::Append {
            event: Appended::Ext(event),
        });
        self.log()
            .last()
            .map(|event| event.seq)
            .unwrap_or_else(|| panic!("桥记的那一条没记下"))
    }

    /// `by` 记几块事实（`session.note`，施工 KF-1：带 `keep` 的常驻），不开回合。
    pub fn note_as(&mut self, by: By, facts: Vec<ContextInjected>) -> CommandId {
        self.command_as(by, Command::Note { facts })
    }

    /// 照记下的 `to` 开一轮（正在跑的并进去），带接在每次请求最末尾的 `tail`。
    pub fn respond(&mut self, to: &[Seq], tail: Option<&str>) -> CommandId {
        self.command(Command::Respond {
            to: to.to_vec(),
            facts: Vec::new(),
            tail: tail.map(str::to_string),
            direct: false,
        })
    }

    /// 照记下的 `to` 开一轮（正在跑的并进去），带桥交的几块事实 `facts`（施工 FT-1）。
    pub fn respond_with(&mut self, to: &[Seq], facts: Vec<ContextInjected>) -> CommandId {
        self.command(Command::Respond {
            to: to.to_vec(),
            facts,
            tail: None,
            direct: false,
        })
    }
}
