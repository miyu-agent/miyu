//! 调用的事实（施工 X-43、VL-2，`internal/blueprint/skills.md`「脚本」第 2 条）：本机的会话和没关起来的场所会话（例如语音助手
//! `voice:local`、主人本人的私聊）开口的就是主人，后台任务回报、重启恢复这类没人开口的回合也仍是主人（只有这一轮明确有非主人
//! 发言时才不是）；关起来的场所会话（群、陌生人的私聊）回合开始照这一轮的 `speakers`（施工 E-0）算一次开口的是不是机器主人，
//! 记在这一轮上，拿不到的照最严（没有人开口或重启恢复的回合不是主人）。派工具（直接调的、脚本里调的）时照派它的那一轮交
//! [`Caller`]。内核不动。施工 E-M：另记这一轮的模型（交限额时换）和会话日志的目录（没关起来的会话才有），一起交出去。

use std::path::PathBuf;

use miyu_kernel::facts::Speaker;
use miyu_kernel::id::{TurnId, VenueId};
use miyu_tool::{Caller, InUse};

use crate::agents::LOCAL;

/// 一个会话的：它的场所，最近开始的那一轮和那一轮开口的是不是主人，现在的模型，日志的目录，这一轮的人格（施工 TC-1）。
pub(crate) struct Callers {
    venue: VenueId,
    confined: bool,
    round: Option<(TurnId, bool)>,
    model: Option<InUse>,
    log: Option<PathBuf>,
    persona: Option<String>,
    /// 这个场所一段语音至多多长（施工 SD-1）：`session.created` 记的，桥找回时报了新的照新的（施工 VM-2）。
    voice_max_ms: Option<u64>,
}

impl Callers {
    /// 场所是 `venue` 的会话：还没有开始的一轮，还没解析过模型。`log`：交出去的日志目录；`voice_max_ms`：这个场所一段语音
    /// 至多多长（施工 SD-1）。
    pub(crate) fn new(
        venue: VenueId,
        confined: bool,
        log: Option<PathBuf>,
        voice_max_ms: Option<u64>,
    ) -> Callers {
        Callers {
            venue,
            confined,
            round: None,
            model: None,
            log,
            persona: None,
            voice_max_ms,
        }
    }

    /// 回合 `turn` 开始了，开口的是 `speakers`。
    pub(crate) fn start(&mut self, turn: TurnId, speakers: &[Speaker]) {
        self.round = Some((turn, owner(self.confined, speakers)));
    }

    /// 派在 `turn` 这一轮的调用的事实：本机的会话是主人；别的地方有记下这一轮的照记下的，没记下或不是这一轮的照关没关起来
    /// （没关起来的是主人，关起来的不是）。
    pub(crate) fn of(&self, turn: Option<TurnId>) -> Caller {
        let owner = if self.venue.as_str() == LOCAL {
            true
        } else {
            match self.round {
                Some((round, is_owner)) if Some(round) == turn => is_owner,
                _ => !self.confined,
            }
        };
        Caller {
            venue: self.venue.clone(),
            owner,
            model: self.model.clone(),
            log: self.log.clone(),
            permission: None,
            persona: self.persona.clone(),
            voice_max_ms: self.voice_max_ms,
        }
    }
}

impl super::Tools {
    /// 会话的场所（施工 HK-2：发 `tool.after` 照它判谁碰得到这个会话）。
    pub(crate) fn venue(&self) -> &VenueId {
        &self.callers.venue
    }

    /// 回合 `turn` 开始了，开口的是 `speakers`：记下这一轮开口的是不是主人。
    pub(crate) fn round_started(&mut self, turn: TurnId, speakers: &[Speaker]) {
        self.callers.start(turn, speakers);
    }

    /// 派在 `turn` 这一轮的调用的事实（施工 HK-1：问扩展的守卫时交 `owner`）。
    pub(crate) fn caller_of(&self, turn: Option<TurnId>) -> Caller {
        self.callers.of(turn)
    }

    /// 交给内核的限额换了模型（施工 E-M）：以后派的调用照它。
    pub(crate) fn model_in_use(&mut self, model: Option<InUse>) {
        self.callers.model = model;
    }

    /// 场所的语音上限换了（施工 VM-2）：以后派的调用照它。
    pub(crate) fn voice_in_use(&mut self, voice_max_ms: Option<u64>) {
        self.callers.voice_max_ms = voice_max_ms;
    }

    /// 会话这时的人格（施工 TC-1）：交限额时一起换，以后派的调用照它。
    pub(crate) fn persona_in_use(&mut self, persona: Option<&str>) {
        self.callers.persona = persona.map(str::to_string);
    }
}

/// 这一轮开口的是不是主人：关起来的会话要有人开口且每个都是（群里几个人有一个不是的就不是，宁严）；没关起来的会话没人开口
/// （例如后台任务回报、重启恢复）仍是主人，只有明确出现非主人发言才不是。
fn owner(confined: bool, speakers: &[Speaker]) -> bool {
    (!confined || !speakers.is_empty()) && speakers.iter().all(|speaker| speaker.owner)
}

#[cfg(test)]
mod tests;
