//! 回报到了（施工 7-2，`internal/blueprint/agents.md` 第三条，`internal/blueprint/kernel/session.md`「回报」）：子会话交来的回报
//! （命令 `Report`，记 `child.reported`），执行器交来的后台命令结束（输入 `JobEnded`，记 `job.reported`）。
//!
//! 回报不带回合编号（2026-09-30 定）：它不属于哪一轮，撤哪一轮都不会跟着拿走（别处来的留着）。回合中途到的，照它在
//! 日志里的位置和请求看到的范围排，下一次请求就在那一步的工具结果后面。
//!
//! 记下以后看叫不叫醒她：闲着的，这时开得了就由它开一轮；正忙的，排进这一轮的回报队，照排队的消息下一次请求听到，回合
//! 结束时还没听到的接着开下一轮（[`Session::finish_turn`]）。只记下的几种不叫醒；闲着时开不了的记在一边，恢复了撤销、
//! 这时开得了，由最后那条接着开（[`Session::wake_deferred`]）。

use super::action::{Action, Reason, StopReason};
use super::input::Input;
use super::turn::Stage;
use super::{Session, rejected};
use crate::event::{
    Body, ChildReason, ChildReported, Event, JobKind, JobReason, JobReported, Span,
};
use crate::id::{CommandId, JobId, Seq, SessionId};
use crate::ledger::{Ledger, LedgerError};
use crate::origin::By;
use crate::time::Timestamp;

/// 一条会叫醒她的回报：序号、它的 `cause`、是谁的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Arrived {
    pub(super) seq: Seq,
    pub(super) cause: Option<CommandId>,
    pub(super) waker: Waker,
}

/// 别处来的、会叫醒她的一条是谁的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Waker {
    /// 派出去的一个任务：它的回报、子代理的留言（施工 7-7）。派它的那一轮撤掉了的不叫醒。
    Job(JobId),
    /// 别的 harness 发来的话（施工 7-10，`kernel/session.md`「别的 harness 发来的话」）：不是哪个任务的，没有「派它的那一轮
    /// 撤掉了」这回事，一律叫醒。
    Harness,
    /// 别的会话发来的话（施工 C-2，`peers.rs`）、等的会话空下来了的通知（施工 C-6）：和别的 harness 发来的话一样，一律叫醒。
    Peer,
    /// 到点的定时任务、循环交进来的话（施工 J-1 上）：同别的 harness 发来的话，一律叫醒；正在跑一轮的，排在这一轮后面。
    /// `unattended` 是人建的定时任务（施工 SC-1，[`crate::origin::Schedule::unattended`]）：没人看着的一次性会话也由它开轮。
    /// `typed` 是人敲 `/loop` 的第一次（施工 FX-14，`Command::Kickoff`）：还能恢复撤销也由它开轮。
    Schedule {
        /// 没人看着的一次性会话也开。
        unattended: bool,
        /// 人敲的：不看撤销。
        typed: bool,
    },
    /// 照记下的几条并进正在跑的这一轮（施工 O-14 下，`turn.joined`）：照回报排，下一步听到，没听到就接着开。
    Joined,
}

impl Session {
    /// 还在跑的后台命令和子代理，照编号，每一个照派它的 `job.started` 的几格（施工 9-6 上）：协议照它回 `subscribe`。
    pub fn running_started(&self) -> Vec<crate::event::JobStarted> {
        self.ledger.running_started()
    }

    /// 日志里用过的任务编号最后一段最大的数（施工 7-5；照最后一段数，施工 7-1 补）：撤掉的回合里派的也算，一个都没派过的
    /// 是 0。纯查询：会话 actor 造会话、载入以后照它建领号的，新派的任务从下一个数起（`session/tools.md`「任务编号」）。施工
    /// 8-9 从 `session.rs` 挪来，那边放不下了。
    pub fn last_job_number(&self) -> u64 {
        self.ledger.last_job_number()
    }

    /// 派出去、一次都还没回报过的子代理的子会话（施工 7-6）：撤掉的回合里派的也在，被停掉的不在。纯查询：会话 actor 载入
    /// 以后把它们叫起来，崩了的、重启了的由它们自己补报、接着干（`agents.md` 第八条）。
    pub fn waiting_children(&self) -> Vec<SessionId> {
        self.ledger.waiting_children().cloned().collect()
    }

    /// 撤销这几轮时要停的（施工 7-8，`agents.md` 第七条第 1 条）：在这几轮里派出去、还在跑的任务，照编号（账本的
    /// `running_jobs`）。只撤一截的只停那一截里派的（施工 UN-2）。`by`、`cause` 是撤销的人和命令。一个都没有的不出。
    pub(super) fn stop_undone(&self, span: Span<'_>, by: &By, cause: &CommandId) -> Option<Action> {
        let running = self.ledger.running_jobs();
        let jobs: Vec<JobId> = self
            .history
            .dispatched_in(span)
            .into_iter()
            .filter(|job| running.contains(job))
            .collect();
        (!jobs.is_empty()).then(|| Action::StopJobs {
            jobs,
            by: by.clone(),
            cause: Some(cause.clone()),
            reason: StopReason::Undone,
        })
    }

    /// 子会话交来的回报：记一条 `child.reported`，`by` 是发命令的子会话，`cause` 是这个命令；落了盘回应，附上它的序号。
    /// 对不上一个还会报的子代理的（账本的几条），拒绝，`unknown_job`，什么都不记。这个子代理最近一次回报就是这个命令
    /// 交来的，是重交的：照上一次回应，什么都不记（施工 7-6）。快照里有写还在跑的那几份字的，记下这一刻别的子代理里还有
    /// 谁在跑（[`Session::other_subagents`]，施工 SA-1）。
    pub(super) fn report(
        &mut self,
        id: CommandId,
        by: By,
        at: Timestamp,
        mut reported: ChildReported,
    ) -> Vec<Action> {
        // 同一份回报再交一次（子会话载入时，施工 7-6）：最近一次回报就是这个命令交来的，照上一次回应，不再记。记着的最近
        // 1024 个编号以外的，也认得出。
        if let Some(seq) = self.ledger.reported_as(&reported.job, &id) {
            self.recent.insert(id.clone(), vec![seq]);
            return self.reply_when_stored(id, vec![seq]);
        }
        reported.running = self
            .policy
            .reports
            .others
            .then(|| self.other_subagents(&reported.job));
        let job = reported.job.clone();
        let body = Body::ChildReported(Box::new(reported));
        let Ok(mut events) = self.arrive(at, by, Some(id.clone()), body) else {
            return vec![rejected(id, Reason::UnknownJob)];
        };
        self.accept(id, vec![events[0].seq]);
        events.extend(self.heard(at, &job));
        vec![Action::Append(events)]
    }

    /// 这个会话派的子代理里除了 `job` 还在跑的，照编号（施工 SA-1，#91）：账本的还在跑的任务（[`Ledger::running_started`]：
    /// 欠着一份回报、没被停掉）里是子代理的，派它的那一轮撤掉了的不算（她看不到派它的那次调用，回报也不渲染）。孙代理是
    /// 子会话自己的账，别的会话的子代理不在这个账本里，都不会混进来。
    fn other_subagents(&self, job: &JobId) -> Vec<JobId> {
        self.ledger
            .running_started()
            .into_iter()
            .filter(|started| started.what == JobKind::Agent && started.job != *job)
            .filter(|started| {
                self.history
                    .dispatched(&started.job)
                    .is_some_and(|dispatched| !dispatched.undone)
            })
            .map(|started| started.job)
            .collect()
    }

    /// 等着的前台子代理 `job` 报回来了（施工 T-1 下）：这一步不再等它；都报回来、调用也都有了结果的，这一步齐了，落了盘请求
    /// 下一次。不是这一步在等的，什么都不做。交回追加的事件。
    fn heard(&mut self, at: Timestamp, job: &JobId) -> Vec<Event> {
        let Some(turn) = self.turn.as_mut() else {
            return Vec::new();
        };
        let cause = turn.cause.clone();
        let Stage::Tools(step) = &mut turn.stage else {
            return Vec::new();
        };
        let before = step.awaiting.len();
        step.awaiting.retain(|waiting| waiting != job);
        if step.awaiting.len() == before || !step.finished() {
            return Vec::new();
        }
        self.finish_step(at, cause)
    }

    /// 执行器交来的后台命令结束：记一条 `job.reported`，`by`、`cause` 照交来的。对不上一个还没结束的后台命令的，不理。
    /// 读回日志的时候到的先放着，读回来记了撤销再记：读回的那一段要连到追加过的最后一条（`revert.rs`）。
    pub(super) fn job_ended(
        &mut self,
        at: Timestamp,
        by: By,
        cause: Option<CommandId>,
        reported: JobReported,
    ) -> Vec<Action> {
        if let Some(reading) = self.reading.as_mut() {
            reading.later.push(Input::JobEnded {
                at,
                by,
                cause,
                reported,
            });
            return Vec::new();
        }
        match self.arrive(at, by, cause, Body::JobReported(Box::new(reported))) {
            Ok(events) => vec![Action::Append(events)],
            Err(_) => Vec::new(),
        }
    }

    /// 记下一条回报，看叫不叫醒她。交回追加的事件：回报那一条，和由它开的那一轮的开头。过不了账本的什么都不记。
    pub(super) fn arrive(
        &mut self,
        at: Timestamp,
        by: By,
        cause: Option<CommandId>,
        body: Body,
    ) -> Result<Vec<Event>, LedgerError> {
        let wake = job_of(&body)
            .filter(|job| wakes(&body) && !self.ledger.foreground(job))
            .map(Waker::Job);
        self.land(at, by, cause, body, wake)
    }

    /// 记下别处来的一条（回报，子代理的留言：施工 7-7，别的 harness 发来的话：施工 7-10），不带回合编号；`wake` 是它会叫醒
    /// 她时是谁的。会叫醒她的、派它的那一轮还在的：正忙排进这一轮的回报队，闲着、这时开得了由它开一轮，开不了的记在一边。
    /// 交回追加的事件：这一条，和由它开的那一轮的开头。过不了账本的什么都不记。
    pub(super) fn land(
        &mut self,
        at: Timestamp,
        by: By,
        cause: Option<CommandId>,
        body: Body,
        wake: Option<Waker>,
    ) -> Result<Vec<Event>, LedgerError> {
        // 任务要报告了：挂在它下面还没了结的嵌套调用先收（施工 M-1）。
        self.close_nested(at, &body);
        let event = Event {
            seq: self.ledger.next_seq(),
            at,
            turn: None,
            by,
            cause,
            body,
        };
        self.commit(&event)?;
        let Some(waker) = wake else {
            return Ok(vec![event]);
        };
        let hidden = self.hidden(&waker);
        let arrived = Arrived {
            seq: event.seq,
            cause: event.cause.clone(),
            waker,
        };
        let mut events = vec![event];
        // 别的 harness、别的会话、定时交进来的话不是可信的人说的（施工 SEC-9）：并进这一轮的，这一轮从这一刻起照关着判。
        let unprompted = !hidden && !matches!(arrived.waker, Waker::Job(_));
        if let Some(turn) = self.turn.as_mut() {
            if !hidden {
                turn.reports.push(arrived);
            }
            if unprompted {
                turn.trust = turn.trust.and(super::Trust::Unprompted);
            }
        } else if !hidden && self.can_wake(&arrived.waker) && !self.held_back(&arrived.waker) {
            events.extend(self.open_turn(at, arrived.seq, arrived.cause));
        } else {
            self.deferred.push(arrived);
        }
        Ok(events)
    }

    /// 记在一边的回报，这时开得了、派它的那一轮还在的，由最后那条开一轮（「回报」第 7 条）：恢复了撤销以后。有回合在
    /// 进行、这时开不了、没有这样的，什么都不做。交回追加的事件。
    pub(super) fn wake_deferred(&mut self, at: Timestamp) -> Vec<Event> {
        if self.turn.is_some() {
            return Vec::new();
        }
        let Some(last) = self
            .deferred
            .iter()
            .rev()
            .find(|arrived| {
                self.can_wake(&arrived.waker)
                    && !self.hidden(&arrived.waker)
                    && !self.held_back(&arrived.waker)
            })
            .cloned()
        else {
            return Vec::new();
        };
        self.open_turn(at, last.seq, last.cause)
    }

    /// 载入时：有 `job.started`、还没报过结束的后台命令，进程跟着崩了的核心没了，照编号各补一条 `job.reported`
    /// （`aborted`），`by` 是内核，没有 `cause`，时刻是载入的那一刻（施工 7-3，`agents.md` 第八条第 1 条，不变量 8）。
    /// 不写用时、输出：进程什么时候没的不知道。只记下，不叫醒她。交回追加的事件。
    ///
    /// # Panics
    ///
    /// 过不了账本：内核自己的 bug，和内核自己造的别的事件一样停下。
    pub(super) fn abort_commands(&mut self, at: Timestamp) -> Vec<Event> {
        let mut events = Vec::new();
        for job in self.ledger.running_commands() {
            let reported = JobReported {
                job,
                reason: JobReason::Aborted,
                exit_code: None,
                signal: None,
                by_model: false,
                duration_ms: None,
                output: None,
                chars: None,
                tail: None,
            };
            match self.arrive(at, By::Kernel, None, Body::JobReported(Box::new(reported))) {
                Ok(recorded) => events.extend(recorded),
                Err(error) => {
                    panic!("the kernel's own event failed the ledger, a kernel bug: {error}")
                }
            }
        }
        events
    }

    /// 没人看着的一次性会话：`miyu ask` 开的，这时没有头订阅着。回报只记下，等人开口（2026-09-29 项目主人定）。
    pub(super) fn unwatched(&self) -> bool {
        self.oneshot && !self.watched
    }

    /// 没人看着的一次性会话里这一条也开得了轮（施工 SC-1）：人建的定时任务到点交进来的。别的在那种会话里只记下。
    pub(super) fn attended(&self, waker: &Waker) -> bool {
        !self.unwatched()
            || matches!(
                waker,
                Waker::Schedule {
                    unattended: true,
                    ..
                }
            )
    }

    /// 闲着时 `waker` 的这一条这时开得了一轮：能恢复撤销的时候不开，恢复了或者人说了下一句再说（`02-内核.md` 第六节
    /// 「撤销与恢复」），人敲 `/loop` 的第一次同人说了一句、照开（施工 FX-14）；没人看着的一次性会话不开，人建的定时任务除外
    /// （[`Session::attended`]）；要重启了的不开（施工 7-3）。
    /// 读回日志的时候回报到不了这里：后台命令结束先放着，子会话的回报照别的命令拒绝。
    fn can_wake(&self, waker: &Waker) -> bool {
        self.attended(waker)
            && !self.ledger.sealed()
            && !self.restarting
            && (self.ledger.last_reverted().is_none()
                || matches!(waker, Waker::Schedule { typed: true, .. }))
    }

    /// 派它的那一轮撤掉了：回报不渲染，也不叫醒她（`agents.md` 第七条第 2 条）。没派过的一样。别的 harness、别的会话发来的
    /// 话不是哪个任务的，不会这样。
    fn hidden(&self, waker: &Waker) -> bool {
        match waker {
            Waker::Job(job) => self
                .history
                .dispatched(job)
                .is_none_or(|dispatched| dispatched.undone),
            Waker::Harness | Waker::Peer | Waker::Schedule { .. } | Waker::Joined => false,
        }
    }
}

/// 这条回报叫不叫醒她（`agents.md` 第三条第 3 条）：她自己用 `jobs` 停的（两种都带 `by_model`，子代理的施工 7-4 加）、撤销
/// 停掉的、重启停掉的、崩了的，只记下；别的叫醒，被人停掉的子代理也叫醒，她不会白等。不认识的原因叫醒：她至少知道结束了。
fn wakes(body: &Body) -> bool {
    match body {
        Body::JobReported(reported) => match reported.reason {
            JobReason::Exited
            | JobReason::TimedOut
            | JobReason::TooLarge
            | JobReason::TooChatty
            | JobReason::Other(_) => true,
            JobReason::Stopped => !reported.by_model,
            JobReason::Undone | JobReason::Restarted | JobReason::Aborted => false,
        },
        Body::ChildReported(reported) => match reported.reason {
            ChildReason::Stopped => !reported.by_model,
            ChildReason::Undone | ChildReason::Aborted => false,
            ChildReason::Done | ChildReason::Other(_) => true,
        },
        // 监视的命令出的行（施工 MN-1 上）：照回报叫醒她。
        Body::JobLines(_) => true,
        _ => false,
    }
}

/// 回报说的是哪个任务；别的事件没有。
fn job_of(body: &Body) -> Option<JobId> {
    match body {
        Body::JobReported(reported) => Some(reported.job.clone()),
        Body::ChildReported(reported) => Some(reported.job.clone()),
        Body::JobLines(lines) => Some(lines.job.clone()),
        _ => None,
    }
}

/// 这一条到了会叫醒她：交回是谁的（载入时算记在一边的用）。会叫醒她的回报，这个会话派的子代理发来的留言（施工 7-7），
/// 别的 harness 发来的话（施工 7-10，`messages.rs`），别的会话发来的话（施工 C-2），等的会话空下来了的通知（施工 C-6）；
/// 别的没有。`ledger` 是记过这一条的账本。
pub(super) fn waking(ledger: &Ledger, event: &Event) -> Option<Waker> {
    match &event.body {
        Body::MessageUser(_) => super::messages::sent_by(ledger, &event.by),
        Body::PeerIdle(idle) => super::peers::idle_wakes(idle).then_some(Waker::Peer),
        body => job_of(body)
            .filter(|job| wakes(body) && !ledger.foreground(job))
            .map(Waker::Job),
    }
}
