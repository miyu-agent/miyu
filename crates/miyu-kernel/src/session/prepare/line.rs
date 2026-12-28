//! 到线了（`internal/blueprint/compaction.md` 第十五条第 3、4、5 条）：后台压好的用不用得上、先不先压、在路上的等不等。

use super::{Prepared, State};
use crate::id::Seq;
use crate::request::Request;
use crate::session::Session;
use crate::session::action::Action;
use crate::session::compaction::{Due, settle};
use crate::time::Timestamp;

impl Session {
    /// 到线了（第十五条第 3、4、5 条）：自动压缩、手动压缩没附要求的，手里那一份用得上就换上；在路上的那一次用得上就等它
    /// （施工 6-11 下）；不然当场压（[`Session::start_compaction`]）。压好了用不上的扔掉；在路上用不上的留着，晚到了照
    /// 「还用得上」再判。
    pub(in crate::session) fn begin_compaction(&mut self, at: Timestamp, due: Due) -> Vec<Action> {
        // 光换清单就够的（施工 CT-5）不等、也不用压好的那一份摘要：原话比转述可靠。
        if let Some((upto, sheet)) = self.outline_enough(&due, self.bar(&due)) {
            return self.outline_now(at, Due { upto, ..due }, sheet);
        }
        if let Some(prepared) = self.take_prepared(&due) {
            return self.swap(at, due, prepared);
        }
        match self.awaitable(&due) {
            Some(written) => self.await_prepared(at, due, written),
            None => self.start_compaction(at, due),
        }
    }

    /// 自动压缩到线了先不压（施工 6-11 补，2026-10-10 项目主人定：压缩不等）：开关开着、手里没有一份用得上的（有的照
    /// [`Session::begin_compaction`] 换上）、请求还放得下（加上输出预留不超过窗口），而且在路上的那一次还用得上、或者
    /// 一次都没有（照发以后 [`Session::prepare_up`] 在后台起压）。
    pub(in crate::session) fn defer_compaction(&self, due: &Due, request: &Request) -> bool {
        if !self.prepare.on || self.restarting || due.instructions.is_some() {
            return false;
        }
        // 光换清单就够的（施工 CT-5）当场就换好，不用往后推。
        if self.outline_enough(due, self.bar(due)).is_some() {
            return false;
        }
        let Some(room) = self.tail_room() else {
            return false;
        };
        // 后台写不成的，等下去也等不来：当场写。
        if self.prepare.state.is_none() && self.stuck_behind() {
            return false;
        }
        let waiting_one = match &self.prepare.state {
            Some(State::Ready(prepared)) => {
                // 用得上的照换上；用不上的扔掉以后照「一次都没有」。
                // 盖着她还没看过的结果的先不换，照发，看过了再换（施工 CT-6）。
                if self.usable(prepared.upto, prepared.key, room, Some(due.upto))
                    && !self.unread(Some(prepared.upto))
                {
                    return false;
                }
                true
            }
            Some(State::Asking { aside, key, .. }) => {
                self.usable(aside.upto, *key, room, Some(due.upto))
            }
            None => true,
        };
        waiting_one && self.fits(request)
    }

    /// 在路上的那一次等不等（施工 6-11 下）：这一轮开着、没附要求，它起压时的指纹和这时的一样、那里还切得开、以后的尾巴
    /// 不超过 [`Session::tail_room`] 的等，交回它的名字和已经收到的正文字数。
    pub(super) fn awaitable(&self, due: &Due) -> Option<(Seq, u64)> {
        let Some(State::Asking { aside, key, .. }) = &self.prepare.state else {
            return None;
        };
        let room = self.tail_room()?;
        let wanted = self.prepare.on && due.instructions.is_none();
        let read = !self.unread(Some(aside.upto));
        (wanted && read && self.usable(aside.upto, *key, room, Some(due.upto)))
            .then(|| (aside.upto, aside.written()))
    }

    /// 取走压好了的那一份：这一轮开着、没附要求、还用得上的才交回。
    pub(super) fn take_prepared(&mut self, due: &Due) -> Option<Prepared> {
        // 盖着她还没看过的结果的不换，也不扔（施工 CT-6）：主请求出错再来的，那几份只有失败的那一次带着。
        if let Some(State::Ready(prepared)) = &self.prepare.state
            && self.unread(Some(prepared.upto))
        {
            return None;
        }
        let Some(State::Ready(prepared)) = self
            .prepare
            .state
            .take_if(|state| matches!(state, State::Ready(_)))
        else {
            return None;
        };
        // 被动压缩不走这里（`overflow.rs` 照它自己的切法当场压）。
        let wanted = self.prepare.on && due.instructions.is_none();
        let room = self.tail_room()?;
        (wanted && self.usable(prepared.upto, prepared.key, room, Some(due.upto)))
            .then_some(prepared)
    }

    /// 替代到 `upto`、起压时指纹是 `key` 的那一份还用得上：有效历史里 `upto` 以前没变，那里还切得开，以后的尾巴不超过
    /// `room`（[`Session::tail_room`]）。压好了的、在路上的（施工 6-11 下）一样判。
    ///
    /// 这一次正要压到 `now` 的，同一个切点的不看尾巴多大（施工 CT-6）：当场压也是切在这里，留下的一样多，扔掉只是再写一遍。
    pub(super) fn usable(&self, upto: Seq, key: u64, room: u64, now: Option<Seq>) -> bool {
        if self.prefix_key(upto) != key {
            return false;
        }
        let Some(price) = self.price() else {
            return false;
        };
        let weigh = self.weigh(&self.history, &price);
        let ordered = self.history.ordered();
        if settle(&ordered, upto) != Some(upto) {
            return false;
        }
        let tail = ordered
            .iter()
            .filter(|event| event.seq > upto)
            .map(|event| weigh.event(event))
            .fold(0, u64::saturating_add);
        // `room` 是真值的口径（施工 CT-2）。
        now == Some(upto) || self.scale().apply(tail) <= room
    }
}
