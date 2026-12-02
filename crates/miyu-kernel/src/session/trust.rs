//! 这一轮是谁叫的（施工 SEC-9，2026-12-03 项目主人定，`internal/blueprint/kernel/session.md`「这一轮谁叫的」）：关起来的会话
//! （群、陌生人的私聊）原来一律关在沙盒里，主人本人在群里叫她跑命令也被挡。现在照触发这一轮的人判：全是可信的人（主人本人、
//! 桥报了可信的外部身份，[`By::is_trusted`]）直接叫她的，这一轮照会话的级别跑；有一句不可信的、判官和看一眼开的（桥没写
//! `direct`）、没有人叫的（事实、定时、回报、别的会话、别的 harness、内核接着开的）照旧关着。
//!
//! 只降不升：回合中途排进来的话、并进来的几条（`turn.joined`）、别的 harness、别的会话、定时交进来的话一到，有一样不可信，这一轮
//! 从这一刻起照关着判；后台命令、子代理的回报是她自己派出去的事，不算。派调用那一刻记下（`step::Pending::trusted`），过链和跑
//! 照同一份：已经派出去的不追溯。内核只算可信不可信，关不关由执行器照会话的 `confined` 合起来定。
//!
//! 只在内存里：载入以后接着干的那一轮照那时排着队的几句重算，别的回合照触发的那一条算。

use super::Session;
use super::jobs::Waker;
use super::turn::Turn;
use crate::event::Body;
use crate::id::{Seq, TurnId};
use crate::origin::By;

/// 这一轮照谁叫的判（施工 SEC-9）。前两种可信，关起来的会话里这一轮照会话的级别跑；别的照旧关着。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// 叫这一轮的全是主人本人。
    Owner,
    /// 全是可信的人，至少一个不是主人本人（桥报了可信的）。
    Trusted,
    /// 有一句是不可信的人说的。
    Member,
    /// 不是直接叫她的：桥照判官、看一眼开的，`session.respond` 没写 `direct`。
    Judged,
    /// 没有人叫：事实、定时、回报、别的会话、别的 harness、内核接着开的。
    Unprompted,
}

impl Trust {
    /// 可信：关起来的会话里这一轮照会话的级别跑。
    #[must_use]
    pub fn trusted(self) -> bool {
        matches!(self, Trust::Owner | Trust::Trusted)
    }

    /// 写进运行日志的名字：`owner`、`trusted`、`member`、`judged`、`unprompted`。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Trust::Owner => "owner",
            Trust::Trusted => "trusted",
            Trust::Member => "member",
            Trust::Judged => "judged",
            Trust::Unprompted => "unprompted",
        }
    }

    /// 说了一句的人 `by` 算哪种：主人本人、可信的、不可信的人；不是人的（模块、定时、别的会话、别的 harness、内核）没有人叫。
    pub(super) fn of(by: &By) -> Trust {
        match by {
            by if by.is_owner() => Trust::Owner,
            by if by.is_trusted() => Trust::Trusted,
            By::External(_) => Trust::Member,
            _ => Trust::Unprompted,
        }
    }

    /// 两样合起来：都可信的才可信（主人和可信的人合起来算可信的人），不可信的照先到的那一样。
    pub(super) fn and(self, other: Trust) -> Trust {
        match (self, other) {
            (Trust::Owner, Trust::Owner) => Trust::Owner,
            (mine, theirs) if mine.trusted() && theirs.trusted() => Trust::Trusted,
            (mine, _) if !mine.trusted() => mine,
            (_, theirs) => theirs,
        }
    }

    /// 几样合起来（[`Trust::and`]）；一样都没有的没有人叫。
    pub(super) fn all(each: impl IntoIterator<Item = Trust>) -> Trust {
        each.into_iter()
            .reduce(Trust::and)
            .unwrap_or(Trust::Unprompted)
    }
}

impl Session {
    /// 第 `seq` 条算哪种：人说的话照说的人（[`Trust::of`]），别的（事实、回报、内核记的）没有人叫。不在手上的历史里的同样。
    pub(super) fn spoken(&self, seq: Seq) -> Trust {
        self.history
            .events()
            .iter()
            .rev()
            .find(|event| event.seq == seq)
            .map_or(Trust::Unprompted, |event| match &event.body {
                Body::MessageUser(_) => Trust::of(&event.by),
                _ => Trust::Unprompted,
            })
    }

    /// 几条合起来算哪种（[`Trust::all`]）。
    pub(super) fn spoken_all(&self, seqs: &[Seq]) -> Trust {
        Trust::all(seqs.iter().map(|&seq| self.spoken(seq)))
    }

    /// 正在跑的这一轮和它这时算哪种：没有回合的没有。执行器照它记运行日志（施工 SEC-9）。
    #[must_use]
    pub fn trust(&self) -> Option<(TurnId, Trust)> {
        self.turn.as_ref().map(|turn| (turn.id, turn.trust))
    }

    /// 这一轮从这一刻起照 `heard` 降（只降不升）。没有回合的什么都不做。
    pub(super) fn lower_trust(&mut self, heard: Trust) {
        if let Some(turn) = self.turn.as_mut() {
            turn.trust = turn.trust.and(heard);
        }
    }

    /// 结束的回合 `turn` 带进接着开的那一轮的几句算哪种：还没被请求听到的排队消息、并进来的几条（照并进来时算的）、别的
    /// harness、别的会话、定时交进来的话；她自己派出去的回报不算。一样都没有的没有人叫。
    pub(super) fn carried(&self, turn: &Turn) -> Trust {
        let queued = turn.queued.iter().map(|(seq, _)| self.spoken(*seq));
        let reports = turn
            .reports
            .iter()
            .filter_map(|arrived| match arrived.waker {
                Waker::Job(_) => None,
                Waker::Joined => Some(
                    turn.joins
                        .iter()
                        .find(|(seq, _)| *seq == arrived.seq)
                        .map_or(Trust::Unprompted, |(_, trust)| *trust),
                ),
                Waker::Harness | Waker::Peer | Waker::Schedule { .. } => Some(Trust::Unprompted),
            });
        Trust::all(queued.chain(reports))
    }
}
