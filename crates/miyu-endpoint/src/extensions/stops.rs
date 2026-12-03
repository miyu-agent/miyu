//! 这次运行里人叫停的扩展（施工 EX-9，`internal/blueprint/extensions.md`「怎么走」第 10 条）：`extension.stop` 记下，
//! `extension.start`、`extension.restart`、开关一开一关都抹掉。只在内存里：核心重启表就空了，照开关来，同 `systemctl stop`。
//!
//! 停用（开关）和停进程是两回事（项目主人 2026-12-03 定）：记在这里的包开关照旧开着，它的命令、工具、配置都在，只是这次运行里
//! 自动的路（[`crate::Core::launch`]：装卸、升级以后照开关拉起）不拉起它，记成停下 `requested`。崩溃重启在看管的任务里，叫停时
//! 任务已经停了，走不到。

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

/// 叫停了的包的编号：核心一份。
#[derive(Default)]
pub(crate) struct Stops(Mutex<BTreeSet<String>>);

impl Stops {
    fn set(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 记下包 `id` 叫停了。
    pub(crate) fn mark(&self, id: &str) {
        self.set().insert(id.to_string());
    }

    /// 抹掉包 `id` 叫停的记号：没有的不动。
    pub(crate) fn clear(&self, id: &str) {
        self.set().remove(id);
    }

    /// 包 `id` 这次运行里叫停了。
    pub(crate) fn has(&self, id: &str) -> bool {
        self.set().contains(id)
    }
}
