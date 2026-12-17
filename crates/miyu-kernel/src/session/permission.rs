//! 切权限级别（`internal/designs/02-内核.md` 第六节「权限级别怎么切」）：人切，内核记；收紧当场生效，
//! 放宽等下一次请求；只读时拦写文件的调用；请求之前把事实查一遍，变了的才注入。

use super::action::{Action, Reason};
use super::turn::Stage;
use super::{Session, accepted, rejected};
use crate::event::{Body, Event, Level, Permission, PolicyChanged};
use crate::facts::Environment;
use crate::id::CommandId;
use crate::origin::By;
use crate::time::Timestamp;

impl Session {
    /// 人这一刻设的权限级别：`session.created` 的，之后每一条带 `permission` 的 `session.policy_changed` 换掉它，撤销、恢复跟着
    /// 有效历史走。放宽了还没到下一次请求的，这里已经是放宽的（头照它画）。协议照它回 `subscribe`（施工 9-6 上）。
    pub fn permission(&self) -> &Permission {
        &self.permission
    }

    /// 切权限级别：照现在的合出新的，记一条 `session.policy_changed`。收紧的当场生效，收紧成
    /// 只读的，这一步里还没派的写文件调用当场拦下；放宽的等下一次请求。回合进行中切的，下一次
    /// 请求之前把事实查一遍，这时正要请求的当场查。和现在一样的，接受，什么都不记。
    pub(super) fn set_permission(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        level: Option<Level>,
        read_only: Option<bool>,
    ) -> Vec<Action> {
        if matches!(level, Some(Level::Other(_))) {
            return vec![rejected(id, Reason::UnknownLevel)];
        }
        let new = Permission {
            level: level.unwrap_or_else(|| self.permission.level.clone()),
            read_only: read_only.unwrap_or(self.permission.read_only),
        };
        if new == self.permission {
            self.recent.insert(id.clone(), Vec::new());
            return vec![accepted(id, Vec::new())];
        }
        // 带上换以前人设的那一级（施工 PL-1）：头照它画这一条以前的几句。
        let body = Body::PolicyChanged(Box::new(PolicyChanged {
            permission: Some(new.clone()),
            from: Some(self.permission.clone()),
            ..PolicyChanged::default()
        }));
        let event = self.record(at, by, Some(id.clone()), body);
        self.accept(id, vec![event.seq]);
        let mut events = vec![event];
        let tighter = rank(&new) < rank(&self.effective);
        self.permission = new;
        if let Some(turn) = self.turn.as_mut() {
            turn.refresh = true;
        }
        if tighter {
            self.effective = self.permission.clone();
            events.extend(self.deny_waiting_writes(at));
        }
        if self
            .turn
            .as_ref()
            .is_some_and(|turn| matches!(turn.stage, Stage::Ready))
        {
            events.extend(self.refresh_facts(at));
        }
        vec![Action::Append(events)]
    }

    /// 要请求了：这一轮里切过级别的，放宽的这时生效，环境、权限、会话编号查一遍，和有效历史里最近
    /// 一块不一样的记成事实（`08-上下文投影.md` C10），再补检查点后面没有的常驻事实（施工 KF-1）；权限变了、她看到过上一块的，用切换那一份写（施工 2-7 补）。
    /// 来回切了一圈的，比出来一样，不注入。
    /// 工作目录写这一轮的：派工具带的是它。
    pub(super) fn refresh_facts(&mut self, at: Timestamp) -> Vec<Event> {
        let Some(turn) = self.turn.as_mut() else {
            return Vec::new();
        };
        // 手动压缩单开的那一轮不查事实（施工 6-8，`compaction.md` 第七条第 4 条）：它不请求主模型；切了级别的，下一轮
        // 开头照常比着注入。
        if turn.manual.is_some() {
            return Vec::new();
        }
        if !std::mem::take(&mut turn.refresh) {
            return Vec::new();
        }
        let cause = turn.cause.clone();
        let environment = Environment {
            offset: self.environment.offset,
            cwd: turn.cwd.clone(),
            dirs: turn.dirs.clone(),
        };
        self.effective = self.permission.clone();
        let facts = self.policy.facts.boundary(
            &self.history,
            at,
            &environment,
            &self.permission,
            (&self.id, self.identity()),
        );
        let mut events: Vec<Event> = facts
            .into_iter()
            .map(|fact| self.record(at, By::Kernel, cause.clone(), Body::ContextInjected(fact)))
            .collect();
        // 常驻的事实接在边界事实后面（施工 KF-1）：压完检查点后面没有的这时补上。
        events.extend(self.restand(at, cause));
        events
    }

    /// 回合中途自动压缩以后，照这一轮真正的触发来源补「对话场合」（施工 SF-1 补）：手动压缩不补，权限刷新不走这里。
    pub(super) fn refill_channel(&mut self, at: Timestamp) -> Option<Event> {
        let turn = self.turn.as_ref().filter(|turn| turn.manual.is_none())?;
        let cause = turn.cause.clone();
        let fact = self
            .policy
            .facts
            .channel_after_compaction(&self.history, turn.asked.as_ref())?;
        Some(self.record(at, By::Kernel, cause, Body::ContextInjected(fact)))
    }

    /// 实际生效的是不是只读。
    pub(super) fn read_only_now(&self) -> bool {
        rank(&self.effective) == 0
    }
}

/// 一份权限有多宽：只读 0、完全放开 2（1 原来是工作区，A16 去掉了）。不认识的级别按最严的算。
fn rank(permission: &Permission) -> u8 {
    if permission.read_only {
        return 0;
    }
    match permission.level {
        Level::Full => 2,
        Level::Other(_) => 0,
    }
}
