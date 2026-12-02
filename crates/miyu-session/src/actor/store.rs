//! 落盘和读回（施工 3-7 中；施工 6-9 从 `actor.rs` 挪出来，那边放不下了）：在阻塞线程里写一批，交给系统写，不强制写盘
//! （施工 IO-1）；撤掉压缩时读回更早的日志（`internal/blueprint/session/actor.md` 第 4 条）。写不进去、读不回来，会话都停下：
//! 内存里的会话和磁盘对不上了，从磁盘重新载入最清楚（`07-存储.md` 第四节「写不进去」）。

use miyu_kernel::event::{
    Body, CompactableChanged, Event, PolicyChanged, Transient, TransientBody,
};
use miyu_kernel::id::{CommandId, Seq};
use miyu_kernel::origin::By;
use miyu_kernel::session::{Input, Outcome};

use std::sync::Arc;

mod forged;

use super::{Actor, Stop, answer};
use crate::TARGET;
use crate::current::{Current, Tally};
use crate::effects;
use crate::goal::Goals;

impl Actor {
    /// 看着落盘的那一格（施工 V-44，`onlooker.rs`）：交给 `Handle` 的那一份。
    pub(crate) fn onlookers(&self) -> crate::onlooker::Onlookers {
        Arc::clone(&self.onlookers)
    }

    /// 这一刻「当前的」几样（施工 9-6 上）：订阅时和订阅在同一步里交回。权限、还在跑的任务照内核这一刻的，累计的照给头看的
    /// 那一份。
    pub(super) fn current(&self) -> Current {
        // 只拿一次锁：同一条语句里拿两次，第一把要到语句结束才放，第二次就等死在它上面（施工 X-6 写测试时撞上的）。
        let counted = self.counted();
        Current {
            permission: self.session.permission().clone(),
            jobs: self.session.running_started(),
            nested: self.session.nested_running(),
            cwd: self.session.cwd().to_string(),
            dirs: self.session.dirs().to_vec(),
            tally: counted.tally.clone(),
            goal: counted
                .goals
                .now()
                .cloned()
                .map(|goal| self.goal_run.shown(goal)),
            persona: self.session.persona().map(str::to_string),
            preset: self.session.preset().map(str::to_string),
            model: self.session.reference().map(str::to_string),
            compactable: self.session.compactable(),
            least_context: self.session.least_context(),
            vision: self.session.vision().map(str::to_string),
            compaction_line: self.session.pinned_line(),
        }
    }

    /// 这一批里换了会话的上下文上限的（施工 CTX-1，设计 68 第四节「下一次请求起生效」）：内核记下就已经是新的，当场交给端口，
    /// 再把端口套过的限额交给内核：压缩线、给头看的限额马上换，不等下一轮。在写盘、回应之前做：回了的命令读得到新的限额。
    /// 换了策略快照的（施工 CT-1：压缩触发线在快照里），给头看的限额照新的重写（`model/line.rs`）；换了场所的语音上限的（施工
    /// VM-2），派调用照新的。
    fn follow_context(&mut self, events: &[Event]) {
        let changed = |pick: fn(&PolicyChanged) -> bool| {
            events
                .iter()
                .any(|event| matches!(&event.body, Body::PolicyChanged(changed) if pick(changed)))
        };
        if changed(|changed| changed.context.is_some()) {
            self.model.cap(self.session.context());
            self.hand(self.model.limits());
        }
        if changed(|changed| changed.policy.is_some()) {
            self.follow_policy();
        }
        // 桥报了新的语音上限（施工 VM-2）：以后派的调用照它。
        if changed(|changed| changed.voice_max_ms.is_some()) {
            self.tools.voice_in_use(self.session.voice_max_ms());
        }
    }

    /// 送完一批以后推给头的（施工 X-8 补、W-12 补）：长期目标变了推一份；有没有能压的变了推一条 `compactable.changed`。头一回
    /// 算只记下：订阅的回应带着这一刻的。`moved` 是假的（这一批全是流式的碎片，施工 V-22）不看有没有能压的：变不了。
    pub(super) fn push_now(&mut self, moved: bool) {
        self.push_goal();
        if !moved {
            return;
        }
        let now = self.session.compactable();
        let before = self.counted().compactable.replace(now);
        if before.is_none_or(|before| before == now) {
            return;
        }
        let (turn, cause) = self
            .session
            .turn_cause()
            .map_or((None, None), |(turn, cause)| (Some(turn), cause));
        let at = self.clock.now();
        self.push(crate::handle::Pushed::Transient(Transient {
            at,
            turn,
            by: By::Kernel,
            cause,
            body: TransientBody::CompactableChanged(CompactableChanged { compactable: now }),
        }));
    }

    /// 载入时照整份日志算的累计（施工 9-6 上）、长期目标（施工 X-6）、有没有能恢复的撤销（施工 FX-12）：放进给头看的那一份，之后每落一批盘加上这一批。
    pub(crate) fn count_from(&self, tally: Tally, goals: Goals) {
        let mut counted = self.counted();
        counted.tally = tally;
        counted.goals = goals;
        // 载入时有没有能恢复的撤销（施工 FX-12）：之后内核每收下一条输入照它的换（`settle_busy`，施工 FX-13）。
        counted.restorable = self.session.restorable();
    }

    /// 给头看的那一份，拿着锁。
    pub(super) fn counted(&self) -> std::sync::MutexGuard<'_, crate::shown::Shown> {
        self.shown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// 在阻塞线程里写，写完交回「落盘了」：交给了系统，不强制写盘（施工 IO-1）。写不进去就停下。撤销、恢复落了盘，她看过的
    /// 照日志重算一遍（施工 4-7 上）：重算不出来的记一条运行日志，照旧用原来的，改的工具照样先核对。
    pub(super) async fn append(&mut self, events: Vec<Event>) -> Result<Option<Input>, Stop> {
        let Some(upto) = events.last().map(|event| event.seq) else {
            return Ok(None);
        };
        let mut store = self.store.take().ok_or(Stop)?;
        let reseen = effects::reverts(&events);
        // 在等扩展守卫的调用有了结果（打断、插话、重启时内核补的）：不等了，掐掉问它的任务（施工 HK-1，`guarding.rs`）。
        self.guarding.settled(&events);
        // 结果落了盘要发 `tool.after` 的（施工 HK-2，`after.rs`）：先写好，写进去了再交给端口。
        let afters = self.afters(&events);
        // 派出去的任务、回报记进名册（施工 7-4）：写不进去的，会话照样停下，记了也不要紧。
        self.jobs.note(&events);
        // 挂在刚报了开始的后台命令下面、等着的脚本调用，这时交进内核（施工 M-3，`tools/nested/port.rs`）。
        self.tools.note_jobs(&events);
        // 压缩、撤销、恢复了的，交过的子目录项目指令清掉重来（施工 P-14 下）。
        self.tools.note_docs(&events);
        // 人话带着她在场所里叫什么的，记忆记住最新的：她当场记的时候认她（施工 E-1 修三）。
        if let Some((memory, _)) = self.tools.memory() {
            memory.heard(&events);
        }
        // 累计的也是（施工 9-6 上）：写完、内核记下「落了盘」之前收件箱不动，订阅插不进来，和它拿到的落盘到哪一条对得上。
        {
            let mut counted = self.counted();
            counted.tally.add(&events);
            counted.goals.add(&events);
        }
        self.goal_run.note(&events);
        self.follow_context(&events);
        // 人换了模型、思考强度：给头看的当场照预演的换（施工 MC-1，`model/foresee.rs`）。
        self.follow_configured(&events).await;
        // 内核截了模型编的下一轮的，记一行（施工 FT-1）。
        forged::note(&events);
        // 阻塞线程带着会话的 span：那边记的 `session index not updated` 也有会话编号（施工 3-8 七补）。
        let span = tracing::Span::current();
        // 这一批结束了几轮：落了盘再交给抽取，从落盘那一刻起算等了多久（施工 FL-2，`Extractor::note_ended`）。
        let ended = events
            .iter()
            .filter(|event| matches!(event.body, Body::TurnEnded(_)))
            .count();
        let onlooker = self.onlookers.get().cloned();
        let written = tokio::task::spawn_blocking(move || {
            span.in_scope(|| {
                let result = store.append(&events);
                // 边读边记，不把整份日志攒在内存里（施工 V-41 中）。
                let seen = (reseen && result.is_ok()).then(|| store.seen());
                let mark = store.mark();
                // 看着落盘的（施工 V-44，判官的记录窗）：写进去了、回应之前交给它，也在这个线程里。
                if let (Some(onlooker), Ok(())) = (&onlooker, &result) {
                    onlooker.appended(&events);
                }
                (store, result, seen, mark)
            })
        })
        .await;
        match written {
            Ok((store, Ok(()), seen, mark)) => {
                self.store = Some(store);
                let at = self.clock.now();
                // 回合结束落了盘：路由在后台查一次额度（施工 QU-1）。
                if ended > 0 {
                    self.model.turn_ended();
                }
                if let Some((memory, _)) = self.tools.memory() {
                    memory.ended(ended, at);
                    // 抽取记一处读起的位置（施工 E-5 补）：这一批里有回合结束的。
                    if let Some(mark) = mark {
                        memory.landed(mark);
                    }
                }
                self.send_afters(afters);
                match seen {
                    Some(Ok(seen)) => self.tools.see(seen),
                    Some(Err(error)) => {
                        tracing::warn!(target: TARGET, error = %error, "seen files not rebuilt");
                    }
                    None => {}
                }
                Ok(Some(Input::Stored { at, upto }))
            }
            Ok((_, Err(error), _, _)) => {
                tracing::warn!(target: TARGET, kind = ?error.kind(), "write failed, stopped");
                Err(Stop)
            }
            Err(error) => {
                if error.is_panic() {
                    tracing::error!(target: TARGET, "panicked, stopped");
                }
                Err(Stop)
            }
        }
    }

    /// 读回日志（施工 6-9）：在阻塞线程里只读地一段一段读，交回第 `from` 条起的。读不了的（日志坏了、磁盘出错），记一行
    /// `read back failed, stopped`，会话停下；读的线程 panic 了，记一行 `panicked, stopped`。
    pub(super) async fn read_back(&mut self, from: Seq) -> Result<Input, Stop> {
        let store = self.store.take().ok_or(Stop)?;
        let read = tokio::task::spawn_blocking(move || {
            let events = store.events_from(from);
            (store, events)
        })
        .await;
        match read {
            Ok((store, Ok(events))) => {
                self.store = Some(store);
                Ok(Input::ReadBack {
                    at: self.clock.now(),
                    from,
                    events,
                })
            }
            Ok((_, Err(error))) => {
                tracing::warn!(target: TARGET, error = %error, "read back failed, stopped");
                Err(Stop)
            }
            Err(error) => {
                if error.is_panic() {
                    tracing::error!(target: TARGET, "panicked, stopped");
                }
                Err(Stop)
            }
        }
    }
}

impl Actor {
    /// 回应命令 `id`：交给等着它的最早的那一头。
    pub(super) fn reply(&mut self, id: CommandId, outcome: Outcome) {
        let Some(waiting) = self.replies.get_mut(&id) else {
            return;
        };
        let first = waiting.pop_front();
        if waiting.is_empty() {
            self.replies.remove(&id);
        }
        if let Some(reply) = first {
            answer(reply, outcome);
        }
    }
}
