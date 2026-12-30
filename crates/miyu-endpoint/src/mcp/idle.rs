//! MCP 工具进程的唤醒和空闲计时（施工 LL-2，`mcp.md`「按需进程」）。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use miyu_kernel::raw::RawJson;
use miyu_kernel::tool::Access;
use miyu_mcp::Client;
use miyu_tool::Spec;

use super::Shared;

type Contract = (String, Access, RawJson);

/// 实际连上后列出的名字、访问类别和参数格式。
#[derive(Default)]
pub(super) struct Contracts(Mutex<BTreeMap<String, Contract>>);

impl Shared {
    pub(super) fn update_contracts(&self, tools: &[miyu_mcp::Tool]) {
        if self.idle.is_none() {
            return;
        }
        let mut contracts = BTreeMap::new();
        for tool in tools {
            if let Some(parameters) = RawJson::of(&tool.input_schema) {
                contracts
                    .entry(super::spec::name(&self.service, &tool.name))
                    .or_insert_with(|| (tool.name.clone(), super::spec::access(tool), parameters));
            }
        }
        *self
            .contracts
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = contracts;
    }

    pub(super) fn has_tools(&self) -> bool {
        !self
            .contracts
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    /// 获准的是原工具。重列后若原名、访问类别或参数格式变了，这次不能用旧声明发给服务。
    pub(super) fn matches_contract(&self, spec: &Spec, original: &str) -> bool {
        self.contracts
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&spec.name)
            .is_some_and(|(name, access, parameters)| {
                name == original && *access == spec.access && *parameters == spec.parameters
            })
    }
}

/// 开着的服务可以等调用唤醒；关掉的一代永远不能复活。
enum Phase {
    Dormant,
    Loading,
    Ready(Arc<Client>),
    Failed,
    Closed,
}

/// 等待启动和已经在跑的调用共用一个计数。发现空闲和禁止获取客户端在同一把锁下完成。
struct Usage {
    phase: Phase,
    calls: usize,
    idle_since: Instant,
}

pub(super) struct Idle {
    state: watch::Sender<Usage>,
}

impl Idle {
    pub(super) fn new(dormant: bool) -> Idle {
        Idle {
            state: watch::Sender::new(Usage {
                phase: if dormant {
                    Phase::Dormant
                } else {
                    Phase::Loading
                },
                calls: 0,
                idle_since: Instant::now(),
            }),
        }
    }

    pub(super) fn acquire(&self) -> Option<Lease<'_>> {
        self.state
            .send_if_modified(|usage| match usage.phase {
                Phase::Dormant | Phase::Loading | Phase::Ready(_) => {
                    usage.calls += 1;
                    true
                }
                Phase::Failed | Phase::Closed => false,
            })
            .then(|| Lease(self))
    }

    /// 睡着的一代收到实际调用才起来，且一次只由一个看管任务拉起。
    pub(super) async fn wake(&self) -> bool {
        let mut state = self.state.subscribe();
        loop {
            let Ok(usage) = state
                .wait_for(|usage| matches!(usage.phase, Phase::Closed) || usage.calls > 0)
                .await
            else {
                return false;
            };
            let closed = matches!(usage.phase, Phase::Closed);
            drop(usage);
            if closed {
                return false;
            }
            if self.state.send_if_modified(|usage| {
                if matches!(usage.phase, Phase::Dormant) && usage.calls > 0 {
                    usage.phase = Phase::Loading;
                    true
                } else {
                    false
                }
            }) {
                return true;
            }
        }
    }

    pub(super) fn loading(&self) {
        self.transition(Phase::Loading);
    }

    pub(super) fn ready(&self, client: Arc<Client>) {
        self.transition(Phase::Ready(client));
    }

    pub(super) fn failed(&self) {
        self.transition(Phase::Failed);
    }

    pub(super) fn close(&self) {
        self.transition(Phase::Closed);
    }

    fn transition(&self, phase: Phase) -> bool {
        self.state.send_if_modified(|usage| {
            if matches!(usage.phase, Phase::Closed) {
                return false;
            }
            usage.phase = phase;
            usage.idle_since = Instant::now();
            true
        })
    }

    /// 等到确实空闲再断开客户端。刚要收时来了调用的，继续等它做完。
    pub(super) async fn expire(&self, duration: Duration) {
        let deadline = |usage: &Usage| {
            (usage.calls == 0 && matches!(usage.phase, Phase::Ready(_)))
                .then(|| usage.idle_since.checked_add(duration))
                .flatten()
        };
        let mut state = self.state.subscribe();
        loop {
            let at = deadline(&state.borrow_and_update());
            if let Some(at) = at {
                tokio::select! {
                    () = tokio::time::sleep_until(at) => {
                        if self.state.send_if_modified(|usage| {
                            if deadline(usage).is_some_and(|deadline| deadline <= Instant::now()) {
                                usage.phase = Phase::Dormant;
                                return true;
                            }
                            false
                        }) {
                            return;
                        }
                    }
                    changed = state.changed() => if changed.is_err() { return; },
                }
            } else if state.changed().await.is_err() {
                return;
            }
        }
    }
}

/// 持有到这次调用结束，包括等待唤醒、取消或超时。
pub(super) struct Lease<'a>(&'a Idle);

impl Lease<'_> {
    /// 客户端取出来后仍可能遇到并发关停，发请求前再核对一遍。
    pub(super) fn is_current(&self, client: &Arc<Client>) -> bool {
        matches!(&self.0.state.borrow().phase, Phase::Ready(current) if Arc::ptr_eq(current, client))
    }

    pub(super) async fn client(&self) -> Option<Arc<Client>> {
        let mut state = self.0.state.subscribe();
        let ready = state
            .wait_for(|usage| {
                matches!(usage.phase, Phase::Ready(_) | Phase::Failed | Phase::Closed)
            })
            .await
            .ok()?;
        match &ready.phase {
            Phase::Ready(client) => Some(Arc::clone(client)),
            _ => None,
        }
    }
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.0.state.send_modify(|usage| {
            usage.calls -= 1;
            if usage.calls == 0 {
                usage.idle_since = Instant::now();
            }
        });
    }
}

#[cfg(test)]
mod tests;
