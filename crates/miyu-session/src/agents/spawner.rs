//! 一次调用的派子代理的端口（施工 7-5；施工 C-9 从 `agents.rs` 挪出来）：领编号、造子会话、把交代连同附件送进去。fork 子代理
//! （施工 A-F 中，`agents.md`「fork 子代理」）经会话表从这次调用那一步分叉，交代前面接上外壳。问顾问（施工 ADV-1，设计 69）
//! 也经这一个端口：填好交给会话表，同步等它答完。

use std::sync::Arc;

use miyu_kernel::event::Permission;
use miyu_kernel::id::{CallId, JobId, SessionId};
use miyu_kernel::origin::{By, Session};
use miyu_kernel::session::{Command, Outcome};
use miyu_store::blob::Blobs;
use miyu_tool::{Advising, AgentPort, NotSpawned, Order, Spawned, Spawning};

use super::{Agents, JOB_DEPTH, command_id};
use crate::TARGET;
use crate::attached::{blocks, kept_for};
use crate::job_ids::JobIds;
use crate::spawn::{Advice, Child, ForkChild, Lineage};

/// 子会话继承父会话的模型和思考强度要的（施工 8-8、SM-2）：父会话这时生效的引用和思考强度；派出去那一刻沙盒开关关没关（施工
/// VL-4）。
#[derive(Debug)]
pub(crate) struct Inherit {
    /// 父会话这时生效的引用：模型或 `@池`；没有的是空的（子会话照它那时的 `models.chat`）。
    pub(crate) reference: Option<String>,
    /// 父会话记的思考强度（施工 SM-1、SM-2）：没有使用模型池时子会话继承它。
    pub(crate) effort: Option<String>,
    /// 父会话的沙盒开关这一刻关着（施工 VL-4，内核的 `Session::sandboxed`）：子会话照它记进自己的 `session.created`，之后父会话
    /// 再换开关不追溯（同分叉照分叉点那一刻的）。本机的会话没有开关，是 `false`。
    pub(crate) unsandboxed: bool,
}

impl Inherit {
    /// 照会话请求模型的端口 `model`（它这时生效的引用）、会话记的思考强度 `effort`、沙盒开关这一刻关没关 `unsandboxed` 抄一份。
    pub(crate) fn of(
        model: &dyn crate::port::ModelPort,
        effort: Option<&str>,
        unsandboxed: bool,
    ) -> Inherit {
        Inherit {
            reference: model.reference(),
            effort: effort.map(str::to_string),
            unsandboxed,
        }
    }

    /// 子会话记下的引用：写了池 `pool` 的是 `@<池>`（施工 8-8 补：这时还解析不解析得出不查，解析不出的子会话照它的路由退回
    /// `models.chat`），没写的是父会话的。
    fn model(&self, pool: Option<&str>) -> Option<String> {
        match pool {
            Some(pool) => Some(format!("@{pool}")),
            None => self.reference.clone(),
        }
    }

    /// 子会话继承的思考强度（施工 SM-2）：没有指定模型池且父会话没有使用模型池时继承父会话的思考强度；
    /// 使用模型池时不继承（设计 51 第二节第 2 条：池不用会话记的那一档）。
    fn effort(&self, pool: Option<&str>) -> Option<String> {
        if pool.is_some()
            || self
                .reference
                .as_deref()
                .is_some_and(|r| r.starts_with('@'))
        {
            return None;
        }
        self.effort.clone()
    }
}

/// 一次调用的派子代理的端口。
pub(super) struct Spawner {
    pub(super) agents: Arc<Agents>,
    /// 这次调用：fork 子代理从它那一步分叉（施工 A-F 中）。
    pub(super) call: CallId,
    pub(super) ids: Arc<JobIds>,
    pub(super) cwd: String,
    pub(super) dirs: Vec<String>,
    pub(super) permission: Permission,
    pub(super) inherit: Inherit,
    /// 这个会话的 blob：交代带的附件存进去（施工 C-9）。
    pub(super) blobs: Blobs,
}

impl AgentPort for Spawner {
    /// 标题不交给子会话：它只给头看，记在 `job.started` 里（工具报）。人格没挑的是无人格（施工 P-4 上），预设照父会话的。
    fn spawn<'a>(&'a self, order: Order<'a>) -> Spawning<'a> {
        let Order {
            prompt,
            pool,
            persona,
            attached,
            fork,
            read_only,
            ..
        } = order;
        Box::pin(async move {
            let job = self.ids.next();
            let agents = &self.agents;
            let parent = &agents.session;
            let job_text = job.to_string();
            // 深度照算（施工 A-F 中）：fork 子代理的工具面照父会话的，到了上限也有 `subagent`，派的时候挡。
            if agents.depth + 1 > JOB_DEPTH {
                tracing::warn!(target: TARGET, job = job_text.as_str(), "subagent too deep");
                return Err(NotSpawned);
            }
            let prompt = match fork {
                true => self.directed(prompt).map_err(|error| {
                    tracing::warn!(target: TARGET, job = job_text.as_str(), error = error.as_str(), "fork directive not read");
                    NotSpawned
                })?,
                false => prompt.to_string(),
            };
            let child = Child {
                lineage: Lineage {
                    parent: parent.clone(),
                    depth: agents.depth + 1,
                    workspace_from: agents.workspace_from.clone(),
                },
                command: command_id(parent, &job, ""),
                persona: persona.map(str::to_string),
                venue: agents.venue.clone(),
                // 只读（施工 SA-1）：父会话的权限照抄，写了只读的再把只读开关打开；父会话只读的本来就开着。
                permission: Permission {
                    read_only: self.permission.read_only || read_only,
                    ..self.permission.clone()
                },
                attended: agents.attended,
                cwd: self.cwd.clone(),
                dirs: self.dirs.clone(),
                model: self.inherit.model(pool),
                preset: agents.preset.clone(),
                images: agents.images,
                confined: agents.confined,
                unsandboxed: self.inherit.unsandboxed,
            };
            // 带的附件接在交代后面（施工 C-9）：先存好，存不下的不造子会话。
            let blocks = blocks(&self.blobs, &prompt, attached).await.map_err(|error| {
                tracing::warn!(target: TARGET, job = job_text.as_str(), error = error.as_str(), "subagent attachments not stored");
                NotSpawned
            })?;
            let made = match fork {
                true => self.forked(child, read_only).await,
                false => agents.port.create(child).await,
            };
            let session = made.map_err(|error| {
                tracing::warn!(target: TARGET, job = job_text.as_str(), error = error.as_str(), "subagent not created");
                NotSpawned
            })?;
            // 造好了、还没交回：这时被掐掉（打断、来了一句话），守着的停掉它（施工 7-5 补）。
            let mut unclaimed = Unclaimed {
                agents: Arc::clone(agents),
                job: job.clone(),
                child: Some(session.clone()),
            };
            // 子会话读得到交代带的附件（施工 3-9 六补）：落进它自己的附件目录。
            let blocks = kept_for(&agents.root, &session, &self.blobs, blocks)
                .await
                .map_err(|error| {
                    tracing::warn!(target: TARGET, job = job_text.as_str(), error = error.as_str(), "subagent attachments not kept");
                    NotSpawned
                })?;
            // 交代原样送进去，不加包装：子会话的场所说明已经说了它来自父会话（第一条第 2 条）。
            let by = By::Session(Session { id: parent.clone() });
            // 没有使用模型池时继承父会话的思考强度（施工 SM-2）：在交代之前记下，子会话第一轮就生效，订阅也能立刻看到。
            if let Some(level) = self.inherit.effort(pool) {
                let configured = agents
                    .port
                    .command(
                        session.clone(),
                        command_id(parent, &job, "/effort"),
                        by.clone(),
                        Command::SetEffort { level: Some(level) },
                    )
                    .await;
                let failed = match configured {
                    Ok(Outcome::Accepted { .. } | Outcome::Recapped { .. }) => None,
                    Ok(Outcome::Rejected { reason, .. }) => {
                        Some(format!("the effort was refused: {}", reason.code()))
                    }
                    Err(error) => Some(error),
                };
                if let Some(why) = failed {
                    tracing::warn!(target: TARGET, job = job_text.as_str(), child = session.as_str(), error = why.as_str(), "subagent effort not configured");
                    return Err(NotSpawned);
                }
            }
            let send = Command::Send {
                blocks,
                urgent: false,
                venue: None,
            };
            let sent = agents
                .port
                .command(
                    session.clone(),
                    command_id(parent, &job, "/prompt"),
                    by,
                    send,
                )
                .await;
            let why = match sent {
                Ok(Outcome::Accepted { .. } | Outcome::Recapped { .. }) => {
                    tracing::info!(target: TARGET, job = job_text.as_str(), child = session.as_str(), "subagent started");
                    unclaimed.child = None;
                    return Ok(Spawned { job, session });
                }
                Ok(Outcome::Rejected { reason, .. }) => {
                    format!("the task was refused: {}", reason.code())
                }
                Err(error) => error,
            };
            tracing::warn!(target: TARGET, job = job_text.as_str(), child = session.as_str(), error = why.as_str(), "subagent not given its task");
            Err(NotSpawned)
        })
    }

    fn pools(&self) -> &[String] {
        &self.agents.pools
    }

    fn personas(&self) -> &[String] {
        &self.agents.personas
    }

    fn forked(&self) -> bool {
        self.agents.forked
    }

    /// 问顾问（施工 ADV-1，设计 69）：照父会话这一刻的样子填好交给会话表，等它答完。顾问会话的权限照父会话、只读开关打开（它
    /// 没有工具，只读是兜底）；场所、工作目录、显示图片、关不关照父会话。原因照原样交回，也记一行运行日志。
    fn advise<'a>(&'a self, question: &'a str, continued: bool) -> Advising<'a> {
        let agents = &self.agents;
        let parent = &agents.session;
        let advice = Advice {
            lineage: Lineage {
                parent: parent.clone(),
                depth: agents.depth + 1,
                workspace_from: agents.workspace_from.clone(),
            },
            command: crate::advice::command(parent, self.call),
            question: question.to_string(),
            continued,
            venue: agents.venue.clone(),
            permission: Permission {
                read_only: true,
                ..self.permission.clone()
            },
            cwd: self.cwd.clone(),
            dirs: self.dirs.clone(),
            images: agents.images,
            confined: agents.confined,
        };
        Box::pin(async move {
            let advised = agents.port.advise(advice).await;
            match &advised {
                Ok(advised) => {
                    tracing::info!(target: TARGET, child = advised.session.as_str(), "advisor answered");
                }
                Err(why) => {
                    tracing::warn!(target: TARGET, error = %why, "advisor did not answer");
                }
            }
            advised
        })
    }
}

impl Spawner {
    /// fork 子代理收到的交代（施工 A-F 中）：外壳（`core/jobs/fork-directive.txt`，去掉末尾的空白）、一个空行、她写的交代。
    fn directed(&self, prompt: &str) -> Result<String, String> {
        let shell = self
            .agents
            .resources
            .fork_directive()
            .map_err(|error| error.to_string())?;
        Ok(format!("{}\n\n{prompt}", shell.trim_end()))
    }

    /// 经会话表从这次调用那一步分叉出子会话（施工 A-F 中）：父会话、层数、命令编号照 `child`，别的照父会话落了盘的日志。
    async fn forked(&self, child: Child, read_only: bool) -> Result<SessionId, String> {
        let placeholder = self
            .agents
            .resources
            .fork_placeholder()
            .map_err(|error| error.to_string())?;
        let fork = ForkChild {
            lineage: child.lineage,
            command: child.command,
            call: self.call,
            placeholder,
            read_only,
        };
        self.agents.port.fork(fork).await
    }
}

/// 造好了、还没交回的子会话（施工 7-5 补，`agents.md` 第一条第 9 条）：派到一半被掐掉的，丢掉时停掉它，不留没人管的
/// 子代理；交回了就不管（`child` 拿走）。
struct Unclaimed {
    agents: Arc<Agents>,
    job: JobId,
    child: Option<SessionId>,
}

impl Drop for Unclaimed {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            self.agents.stop_unclaimed(&self.job, child);
        }
    }
}
