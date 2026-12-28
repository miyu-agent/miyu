//! 正在进行的回合：怎么开、请求怎么发、怎么结束（`internal/designs/02-内核.md` 第六节「回合怎么开、
//! 请求怎么发」「回复怎么收、回合怎么结束」）。
//!
//! 开头那一批落了盘，叫执行器跑回合开始的挂接点；挂接点跑完了、追加过的事件都落了盘，
//! 组装请求，交给执行器去请求模型。请求在路上时的事在 [`super::call`]，调工具在 [`super::tools`]。

use std::collections::BTreeSet;

use super::Session;
use super::action::Action;
use super::breaker::Before;
use super::call::Call;
use super::compaction::{Bar, Due};
use super::input::Input;
use super::manual::Manual;
use super::overflow::Passive;
use super::prepare::Awaiting;
use super::step::Step;
use super::summary::Summarized;
use crate::estimate;
use crate::event::{Body, EndReason, Event, TurnEnded, TurnStarted};
use crate::id::{CommandId, ContentHash, Seq, TurnId};
use crate::origin::{By, Module};
use crate::time::Timestamp;

/// 正在进行的回合。
#[derive(Debug)]
pub(super) struct Turn {
    /// 回合编号：它的 `turn.started` 的序号。
    pub(super) id: TurnId,
    /// 回合里内核造的事件的 `cause`：触发它的那条事件的 `cause`，一个命令引起的事一路
    /// 追得下去。
    pub(super) cause: Option<CommandId>,
    /// 走到了哪一步。
    pub(super) stage: Stage,
    /// 这一轮的工作目录：回合开始时的那一个，派工具时带上。
    pub(super) cwd: String,
    /// 这一轮加进来的目录：回合开始时的那些，判权限、派工具时带上（施工 5-10 上）。
    pub(super) dirs: Vec<String>,
    /// 这一轮请求过几次模型，比步数上限用。重试的不算（施工 3-5 下）。
    pub(super) requests: u32,
    /// 这一轮的步数上限（施工 AE-1）：开轮时照开它的那一条是谁说的定（[`super::Policy::steps_for`]），换策略时重算；没有就是
    /// 不限。
    pub(super) limit: Option<u32>,
    /// 这一步连着出了几次可以重试的错：说完了一次就清零（`retry.rs`）。
    pub(super) retries: u32,
    /// 上一次再来是因为卡住（施工 YC-3）：再卡一次就不再来。说完了一次、出了别的错都清掉。
    pub(super) stalled: bool,
    /// 下一次请求是重试：不算步数。
    pub(super) retrying: bool,
    /// 急着插话的那句话是谁说的、哪个命令：下一次请求之前，还没跑的调用都跳过。
    pub(super) interjected: Option<Interjection>,
    /// 排着队的消息：回合进行中来的，还没被请求看到过。序号和它的命令，照先后。
    pub(super) queued: Vec<(Seq, Option<CommandId>)>,
    /// 请求带过、还没得到回答的消息（施工 4-15 补）：发请求时从排着队的挪过来，撤掉重发、出错重发的接着攒，主请求说完了
    /// 清掉（`call/settle.rs`）。以「打断以后马上发」打断时放回排着队的，打断以后接着开一轮回答它们。
    pub(super) heard: Vec<(Seq, Option<CommandId>)>,
    /// 这一轮里到的、会叫醒她的回报，还没被请求看到过，照先后（施工 7-2，`jobs.rs`）。和排着队的消息一样下一次请求就
    /// 听到了；回合结束时还没听到的接着开下一轮，打断的不开。打断退回时不撤回：不是人说的话。
    pub(super) reports: Vec<super::jobs::Arrived>,
    /// 这一轮里到的、还没记下的监视命令的行（施工 MN-1 上，`watch.rs`）：一条命令一份，下一步问模型以前、回合结束时记下。
    pub(super) lines: Vec<super::watch::Pending>,
    /// 上一次请求以后切过权限级别：下一次请求之前把事实查一遍。
    pub(super) refresh: bool,
    /// 这一步压过了（施工 6-2 下）：压完照常发这一步本来要发的请求，不再压第二次。发了主请求就清掉。
    pub(super) compacted: bool,
    /// 打断了，在等停着的改文件的调用交回来（施工 4-9 再补一）：等齐了才收尾。
    pub(super) interrupting: Option<Interrupting>,
    /// 摘要请求换个样子再发（截短重试、隔离式回退，施工 6-6 中、下，`shorten.rs`）：落了盘再发时照它发。发出去就取走。
    pub(super) again: Option<super::shorten::Again>,
    /// 主请求报了超长，落了盘先压（被动压缩，施工 6-7，`overflow.rs`）。发出去就取走。
    pub(super) passive: Option<super::overflow::Passive>,
    /// 这一步被动压过了：重发的这一次再报超长，照一次失败算，不再压。主请求说完了就清掉。
    pub(super) overflowed: bool,
    /// 这一步被动压过、重发还放不下，连最后一组也压（施工 CT-6）：再报超长就真的结束。主请求说完了就清掉。
    pub(super) squeezed: bool,
    /// 手动压缩单开的这一轮：替代到哪、人附的要求（施工 6-8，`manual.rs`）。平常的回合没有。
    pub(super) manual: Option<Manual>,
    /// 这一轮转述没成的图（施工 8-17，`sight.rs`）：这一轮里不再试，用占位那一句；下一轮再试。
    pub(super) unseen: BTreeSet<ContentHash>,
    /// 她这时在回应的那一条的 `by`（施工 O-2 下，`asked.rs`）：派工具时带上。由触发开的回合才有。
    pub(super) asked: Option<By>,
    /// 这一轮每次请求接在最末尾的一句（施工 RT-1，`session.respond` 的 `tail`）：组装、指纹以后才放进请求，下一轮没有。
    pub(super) tail: Option<String>,
    /// 这一轮等人确认最多等多少毫秒（施工 CD-1，[`Input::TurnStartHooksDone`] 的 `confirm_ms`）。没有的一直等。
    pub(super) confirm_ms: Option<u64>,
    /// 这一轮是谁叫的（施工 SEC-9，`trust.rs`）：开轮时照触发的那几条算，中途只降不升；派调用时记进那一次调用。
    pub(super) trust: super::Trust,
    /// 这一轮并进来的几条各算哪种（施工 SEC-9）：`turn.joined` 的序号和并进来时算的，接着开的一轮照它（[`Session::carried`]）。
    pub(super) joins: Vec<(Seq, super::Trust)>,
}

impl Turn {
    /// 主请求照常说完了一次：这一步连着出错的次数清零，被动压过的记号拿掉（写到输出上限的也算，施工 3-10）。
    pub(super) fn answered(&mut self) {
        self.retries = 0;
        self.stalled = false;
        self.overflowed = false;
        self.squeezed = false;
    }

    /// 派工具时带上的这一轮的几样（施工 O-2 下收成一处）。
    pub(super) fn round(&self) -> super::tools::Round {
        super::tools::Round {
            cwd: self.cwd.clone(),
            dirs: self.dirs.clone(),
            cause: self.cause.clone(),
            asked: self.asked.clone(),
        }
    }
}

/// 打断以后在等停着的调用：谁打断的、哪个命令、排着队的怎么办，等的那一次 `Wake` 的记号。
#[derive(Debug)]
pub(super) struct Interrupting {
    pub(super) by: By,
    pub(super) cause: CommandId,
    pub(super) queued: super::input::Queued,
    /// `Wake` 带的记号：那一步回复的序号，到点送回的 `Woke` 照它对上。
    pub(super) wake: Seq,
}

/// 急着插话：谁说的，哪个命令。跳过的结果 `by` 是说话的人，`cause` 是这个命令。
#[derive(Debug)]
pub(super) struct Interjection {
    pub(super) by: By,
    pub(super) cause: CommandId,
}

/// 回合走到了哪一步。
#[derive(Debug)]
pub(super) enum Stage {
    /// 开头那一批还没全落盘：落到第 `opened` 条，就叫执行器跑回合开始的挂接点。
    Opening {
        /// 开头那一批的最后一条。
        opened: Seq,
    },
    /// 回合开始的挂接点在跑。
    Hooking,
    /// 挂接点跑完了：追加过的事件都落了盘，就发请求。
    Ready,
    /// 看不了图，这一次请求里的这几张图在等转述（施工 8-17，`sight.rs`）：都回来了回到「准备好」，转述落了盘再组装。
    Looking {
        /// 还在等的图。
        waiting: BTreeSet<ContentHash>,
    },
    /// 人打的一条命令在跑（施工 SH-1 上，`shell.rs`）：交回来了记下、回到「准备好」。
    Shell {
        /// 哪一句。
        message: Seq,
    },
    /// 请求在路上。
    Asking(Box<Call>),
    /// 出了可以重试的错，等着再来（施工 3-5 下）：到点了回到「准备好」，照有效历史再组装一次。
    Waiting {
        /// 为哪一次请求等的：出错的那一次。「到点了」照它对上。
        after: Seq,
    },
    /// 这次请求刚说完，正在收拾：回复写好以后，要么结束回合，要么换成调工具。只在处理
    /// 一条输入的当中出现，什么输入都不收。
    Settling,
    /// 回复里有工具调用：这一步的调用走到了哪。
    Tools(Step),
    /// 到线时换上提前压好的那一份，在等执行器重读（施工 6-11 上，`prepare.rs`）：回来了写压缩，回到「准备好」。打断、重启
    /// 照「准备好」收拾，那一份扔掉。
    Swapping(Box<Summarized>),
    /// 到线时提前压的那一次还在路上，等它（施工 6-11 下，`prepare.rs`）：它回来了用得上的换上，用不上的当场压。打断、
    /// 重启照「准备好」收拾，它接着在后台跑。
    Awaiting(Box<Awaiting>),
}

impl Session {
    /// 刚开的回合：编号是它的 `turn.started` 的序号 `started`，`cause` 照交的，走到 `stage`；工作目录、加进来的目录取会话
    /// 现在的环境，别的都是还没开始的样子。平常的回合、手动压缩和清空单开的那一轮、载入时收拾的那一轮都从这里造（施工 6-8 补）。
    pub(super) fn new_turn(&self, started: Seq, cause: Option<CommandId>, stage: Stage) -> Turn {
        Turn {
            id: TurnId::new(started),
            cause,
            stage,
            cwd: self.environment.cwd.clone(),
            dirs: self.environment.dirs.clone(),
            requests: 0,
            limit: self.policy.step_limit,
            retries: 0,
            stalled: false,
            retrying: false,
            interjected: None,
            queued: Vec::new(),
            heard: Vec::new(),
            reports: Vec::new(),
            lines: Vec::new(),
            refresh: false,
            compacted: false,
            interrupting: None,
            again: None,
            passive: None,
            overflowed: false,
            squeezed: false,
            manual: None,
            unseen: BTreeSet::new(),
            asked: None,
            tail: None,
            confirm_ms: None,
            trust: super::Trust::Unprompted,
            joins: Vec::new(),
        }
    }

    /// 由第 `trigger` 条开一个回合：追加 `turn.started`（带着会话现在的工作目录），和变了的环境、权限、会话编号几块事实
    /// （`08-上下文投影.md` C10），到了轮数的角色扮演提示排在它们后面（施工 P-1 补）；空闲时放宽的，这时生效。`cause` 是
    /// 触发它的那条事件的 `cause`。返回追加的事件。
    pub(super) fn open_turn(
        &mut self,
        at: Timestamp,
        trigger: Seq,
        cause: Option<CommandId>,
    ) -> Vec<Event> {
        self.open_turn_on(at, trigger, Vec::new(), cause, None)
    }

    /// 同 [`Session::open_turn`]，照记下的几条开（施工 O-14 上）：`triggers` 排好的序号，`trigger` 是最后一条；别的回合是空的。
    /// `tail` 是这一轮每次请求接在最末尾的一句（施工 RT-1），记在 `turn.started` 上。
    pub(super) fn open_turn_on(
        &mut self,
        at: Timestamp,
        trigger: Seq,
        triggers: Vec<Seq>,
        cause: Option<CommandId>,
        tail: Option<String>,
    ) -> Vec<Event> {
        // 照触发的那几条算这一轮是谁叫的（施工 SEC-9）：照记下的几条开的看那几条，别的看触发的那一条。
        let trust = match triggers.is_empty() {
            true => self.spoken(trigger),
            false => self.spoken_all(&triggers),
        };
        let body = Body::TurnStarted(Box::new(TurnStarted {
            trigger: Some(trigger),
            triggers,
            cwd: Some(self.environment.cwd.clone()),
            dirs: self.environment.dirs.clone(),
            tail: tail.clone(),
        }));
        let started = self.record(at, By::Kernel, cause.clone(), body);
        let opened = Stage::Opening {
            opened: started.seq,
        };
        let mut turn = self.new_turn(started.seq, cause.clone(), opened);
        turn.asked = self.asker(trigger);
        turn.trust = trust;
        turn.limit = self.policy.steps_for(turn.asked.as_ref());
        turn.tail = tail;
        self.turn = Some(turn);
        self.effective = self.permission.clone();
        // 记在一边的回报这一轮就听到了（施工 7-2）：不再由它们另开一轮。
        self.deferred.clear();
        let boundary = self.policy.facts.boundary(
            &self.history,
            at,
            &self.environment,
            &self.permission,
            (&self.id, self.identity()),
        );
        let mut events = vec![started];
        for fact in boundary {
            events.push(self.record(at, By::Kernel, cause.clone(), Body::ContextInjected(fact)));
        }
        // 常驻的事实紧跟在边界事实后面（施工 KF-1）：清空、手动压缩以后在这里回来。
        events.extend(self.restand(at, cause.clone()));
        // 这一轮的话从哪来（施工 VN-1）：照开这一轮的那句话的 `by`，换了地方才说。
        let asked = self.turn.as_ref().and_then(|turn| turn.asked.as_ref());
        let mut facts: Vec<_> = self
            .policy
            .facts
            .channel(&self.history, asked)
            .into_iter()
            .collect();
        facts.extend(self.policy.facts.reminder(&self.history));
        // 换了预设、还没告诉她的，这一轮告诉一次（施工 DM-8）。
        if let (Some(previous), Some(preset)) = (self.reference.announce(), self.reference.preset())
        {
            facts.extend(self.policy.facts.preset_changed(preset, previous));
        }
        for fact in facts {
            events.push(self.record(at, By::Kernel, cause.clone(), Body::ContextInjected(fact)));
        }
        if let (Some(turn), Some(last)) = (self.turn.as_mut(), events.last()) {
            turn.stage = Stage::Opening { opened: last.seq };
        }
        events
    }

    /// 回合开始的挂接点跑完了：执行器退回了默认的，先记一条 `session.policy_changed`（施工 8-10，`configure.rs`）；人格的
    /// 文件改了、带着新快照的哈希的，再记一条、换上放着的策略（施工 P-1 再补，`policy.rs`）；再照交回来的先后追加成
    /// `context.injected`，`by` 是各自的模块，然后回合往下走。回合对不上的、同一个回合第二次来的，不理：打断以后迟到的
    /// 就是这种。
    pub(super) fn turn_start_hooked(&mut self, hooked: Input) -> Vec<Action> {
        let Input::TurnStartHooksDone {
            at,
            turn,
            injected,
            replaced,
            policy,
            prepare,
            auto,
            confirm_ms,
        } = hooked
        else {
            return Vec::new();
        };
        let Some(current) = self.turn.as_mut() else {
            return Vec::new();
        };
        if current.id != turn || !matches!(current.stage, Stage::Hooking) {
            return Vec::new();
        }
        // 自动压缩关着的时候提前压好也一并关着（施工 AC-1）：`prepare_due` 等各处只看 `on`。
        self.prepare.configure(auto, prepare);
        current.confirm_ms = confirm_ms;
        current.stage = Stage::Ready;
        let cause = current.cause.clone();
        let mut events: Vec<Event> = self
            .fall_back(at, cause.clone(), replaced)
            .into_iter()
            .collect();
        events.extend(self.swap_policy(at, cause.clone(), policy));
        for injection in injected {
            let by = By::Module(Module {
                id: injection.module,
            });
            let fact = Body::ContextInjected(injection.fact);
            events.push(self.record(at, by, cause.clone(), fact));
        }
        events.extend(self.refresh_facts(at));
        let mut actions = Vec::new();
        if !events.is_empty() {
            actions.push(Action::Append(events));
        }
        actions.extend(self.advance(at));
        actions
    }

    /// 回合往下走：开头那一批落了盘，叫执行器跑回合开始的挂接点；挂接点跑完了、追加过的
    /// 事件都落了盘，拿有效历史组装请求，交给执行器去请求模型（到了压缩线的先压）（`08-上下文投影.md` 第一节
    /// 第 2 条「先落盘，后请求」）。发请求时算出指纹，和上一次请求的比出第一处不同。
    /// 回复里有工具调用的，回复落了盘就派。`at` 是这一刻：熔断要写事件时照它记（施工 6-6 上）。
    pub(super) fn advance(&mut self, at: Timestamp) -> Vec<Action> {
        let dispatched = self.dispatch();
        if !dispatched.is_empty() {
            return dispatched;
        }
        let Some(turn) = self.turn.as_mut() else {
            return Vec::new();
        };
        match turn.stage {
            Stage::Opening { opened } if self.stored.is_some_and(|stored| stored >= opened) => {
                turn.stage = Stage::Hooking;
                let turn = turn.id;
                // 执行器先照这一轮的配置重新解析会话的引用（施工 8-10）。
                let model = self.reference().map(str::to_string);
                let present = crate::facts::present(&self.history);
                let said = crate::facts::said(&self.history, turn);
                let speakers = crate::facts::speakers(&self.history, turn);
                vec![Action::RunTurnStartHooks {
                    turn,
                    model,
                    present,
                    said,
                    speakers,
                }]
            }
            Stage::Ready if self.unstored.is_empty() => {
                // 她听到人打的命令的这一刻先跑，记下、落了盘再往下走（施工 SH-1 上，`shell.rs`）。
                if let Some(running) = self.run_shell() {
                    return running;
                }
                // 这一轮里到的监视命令的行先记下、落了盘再投影（施工 MN-1 上，`watch.rs`）。
                let lines = self.record_pending_lines(at);
                match lines.is_empty() {
                    true => self.ask(at),
                    false => vec![Action::Append(lines)],
                }
            }
            _ => Vec::new(),
        }
    }

    /// 发这一步的请求：拿有效历史组装，先问熔断（`breaker.rs`）；
    /// 用量过了压缩线的先压（`compaction.rs`），没过的交给执行器去请求模型。
    fn ask(&mut self, at: Timestamp) -> Vec<Action> {
        let Some(seen) = self.stored else {
            return Vec::new();
        };
        // 主请求报过超长的，先压（被动压缩，施工 6-7）。
        match self.turn.as_mut().and_then(|turn| turn.passive.take()) {
            Some(Passive::Due) => return self.passive_compaction(at),
            Some(Passive::Again(due)) => return self.start_compaction(at, due),
            Some(Passive::Outline(due)) => {
                if let Some((upto, sheet)) = self.outline_enough(&due, Bar::Any) {
                    return self.outline_now(at, Due { upto, ..due }, sheet);
                }
            }
            None => {}
        }
        let request = self.policy.assembler.assemble(&self.history);
        // 看不了图的，请求里还没转述过的图先转述，落了盘再组装（施工 8-17，`sight.rs`）。
        if let Some(looking) = self.look(&request) {
            return looking;
        }
        let mut request = self.with_descriptions(request);
        // 手动压缩单开的那一轮：不问熔断，发摘要请求（施工 6-8，`manual.rs`）。
        if let Some(due) = self.manual_due(&request) {
            return self.begin_compaction(at, due);
        }
        match self.before_asking(&request) {
            Before::Send => {}
            // 到线不停（施工 6-11 补）：还放得下、提前压的在路上或者这就起的，照发。
            Before::Compact(due) if self.defer_compaction(&due, &request) => {}
            Before::Compact(due) => return self.begin_compaction(at, due),
        }
        // 放不下整份输出预留、还放得下回答的下限的，这一次的回答压到窗口剩下的（施工 6-11 三补，`breaker.rs`）。
        request.output_cap = self.output_cap(&request);
        // 挑池里的成员时照它剔掉窗口放不下的，和压缩判线是同一个数（施工 Q-4 上）。
        // 换过模型照整份估算算的（施工 CT-6）不是实测，不拿它剔：剔光了请求发不出去，就一直拿不到实测。
        request.used = match self.outgrown(&self.history, &request) {
            Some(_) => None,
            None => self.used(&request),
        };
        // 整份的本地估算记进这一次的 `model.called`，和真值配成一对算倍数（施工 CT-2，`estimate::scale`）。
        let estimate = self.price().map(|price| estimate::whole(&request, &price));
        let fingerprint = request.fingerprint();
        let difference = self
            .last_request
            .as_ref()
            .and_then(|before| fingerprint.first_difference(before));
        // respond 带的那一句（施工 RT-1）：算完指纹才放，驱动编完消息接在最末尾，前面一个字节都不动。
        request.tail = self.turn.as_ref().and_then(|turn| turn.tail.clone());
        // 请求里人这一边的外壳记在这一次请求上（施工 FT-1，`forged.rs`）：回答到了照它认模型编的下一轮。
        let shells = self.facing.face(&request, &fingerprint);
        self.last_request = Some(fingerprint);
        // 过了起压线的，在后台提前压（施工 6-11 上，`prepare.rs`）：排在主请求后面。
        let prepare = self.prepare_up(at, &request);
        let asked = self.newly_asked();
        let Some(turn) = self.turn.as_mut() else {
            return Vec::new();
        };
        if asked.is_some() {
            turn.asked = asked;
        }
        // 带进这次请求的排队消息记下（施工 4-15 补）：撤掉重发、出错重发的，上一次的也还没得到回答，接着攒。
        if std::mem::take(&mut turn.retrying) {
            turn.heard.append(&mut turn.queued);
        } else {
            turn.requests += 1;
            turn.heard = std::mem::take(&mut turn.queued);
        }
        turn.compacted = false;
        turn.interjected = None;
        turn.reports.clear();
        let call = Call::new(seen, &request, difference)
            .facing(shells)
            .estimating(estimate);
        turn.stage = Stage::Asking(Box::new(call));
        let mut actions = vec![Action::CallModel {
            seen,
            request,
            changed: difference,
        }];
        actions.extend(prepare);
        actions
    }

    /// 结束正在进行的回合：追加 `turn.ended`，会话空闲。等它落了盘，再跑回合结束的挂接点。
    /// `by` 是结束它的一方：自己走完的、出错的是内核，被打断的是打断的人。
    pub(super) fn end_turn(
        &mut self,
        at: Timestamp,
        by: By,
        cause: Option<CommandId>,
        reason: EndReason,
    ) -> Event {
        let ended = self.record(at, by, cause, Body::TurnEnded(TurnEnded { reason }));
        if let Some(turn) = self.turn.take() {
            self.closing.push((turn.id, ended.seq));
        }
        ended
    }

    /// `turn.ended` 落了盘的回合，照结束的先后：执行器跑它们回合结束的挂接点（广播，不等结果），答完了的起标题（施工
    /// 3-8 五补）。
    pub(super) fn closed(&mut self) -> Vec<TurnId> {
        let Some(stored) = self.stored else {
            return Vec::new();
        };
        let (done, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.closing)
            .into_iter()
            .partition(|&(_, ended)| ended <= stored);
        self.closing = waiting;
        done.into_iter().map(|(turn, _)| turn).collect()
    }
}
