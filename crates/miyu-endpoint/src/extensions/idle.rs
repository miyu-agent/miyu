//! 纯工具扩展的使用凭据和唤醒（施工 LL-2，蓝图 `extensions.md`）。

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use super::{State, approval, on, processes_of, read_switches};
use crate::Core;

#[derive(Default)]
pub(super) struct Uses {
    wake: bool,
    closing: bool,
    count: usize,
    ended: Option<Instant>,
}

#[derive(Clone)]
pub(super) struct Activity(watch::Sender<Uses>);

impl Default for Activity {
    fn default() -> Self {
        Self(watch::channel(Uses::default()).0)
    }
}

impl Activity {
    pub(super) fn wake(&self) {
        self.0.send_modify(|uses| uses.wake = true);
    }

    pub(super) fn watch(&self) -> UseWatch {
        UseWatch(self.0.subscribe(), self.0.clone())
    }

    fn take(&self) -> Lease {
        self.0.send_modify(|uses| {
            uses.count += 1;
        });
        Lease(self.clone())
    }
}

/// 一次工具调用中的使用凭据，取消和结束走同一个出口。
pub(crate) struct Lease(Activity);

impl Lease {
    /// 回收已经开始的进程不可再借连接。
    pub(crate) fn closing(&self) -> bool {
        (self.0).0.borrow().closing
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        (self.0).0.send_modify(|uses| {
            uses.count -= 1;
            uses.ended = Some(Instant::now());
        });
    }
}

pub(super) struct UseWatch(watch::Receiver<Uses>, watch::Sender<Uses>);

impl UseWatch {
    pub(super) async fn until_woken(&mut self) {
        while {
            let uses = self.0.borrow_and_update();
            !uses.wake && uses.count == 0
        } {
            if self.0.changed().await.is_err() {
                return;
            }
        }
        self.1
            .send_if_modified(|uses| std::mem::take(&mut uses.wake));
    }

    pub(super) fn reopen(&self) {
        self.1.send_modify(|uses| uses.closing = false);
    }

    pub(super) async fn until_idle(&mut self, since: Instant, idle: Duration) {
        loop {
            let until = {
                let uses = self.0.borrow_and_update();
                (uses.count == 0).then(|| uses.ended.unwrap_or(since).max(since) + idle)
            };
            if let Some(until) = until {
                tokio::select! {
                    biased;
                    changed = self.0.changed() => if changed.is_err() { return; },
                    () = tokio::time::sleep_until(until) => {
                        // 和借凭据动同一格。到期时有新调用先借到了，就重算时限。
                        let closed = self.1.send_if_modified(|uses| {
                            if uses.count > 0 || uses.ended.unwrap_or(since).max(since) + idle > Instant::now() {
                                return false;
                            }
                            uses.closing = true;
                            true
                        });
                        if closed {
                            return;
                        }
                    }
                }
            } else if self.0.changed().await.is_err() {
                return;
            }
        }
    }
}

impl Core {
    /// 旧调用只等待自己借到的看管任务，不越过手动停用或重启。
    pub(crate) fn extension_use_current(&self, package: &str, lease: &Lease) -> bool {
        self.extensions
            .slots()
            .get(&super::Instance::of(package))
            .filter(|slot| slot.task.is_some())
            .and_then(|slot| slot.activity.as_ref())
            .is_some_and(|activity| activity.0.same_channel(&(lease.0).0))
    }

    /// 检查当前开关、权限和包清单，再借用看管任务的一份使用凭据。装卸和手动停止与这一段串行。
    pub(crate) async fn use_extension(self: &Arc<Self>, package: &str) -> Option<Lease> {
        let _packaging = self.packaging.lock().await;
        let _op = self.extensions.one_at_a_time().await;
        let packages = self.system_packages();
        let all: Vec<_> = packages.iter().collect();
        let processes = processes_of(&all);
        let manifest = *processes.get(package)?;
        let (switches, _) = read_switches(self);
        if !on(&switches, package, manifest)
            || !approval::unapproved(self, package, manifest).is_empty()
        {
            return None;
        }
        let slots = self.extensions.slots();
        let slot = slots.get(&super::Instance::of(package))?;
        if slot.task.is_none()
            || !matches!(
                slot.status.get().state,
                State::Dormant
                    | State::Starting { .. }
                    | State::Running { .. }
                    | State::Waiting { .. }
            )
        {
            return None;
        }
        Some(slot.activity.as_ref()?.take())
    }
}
