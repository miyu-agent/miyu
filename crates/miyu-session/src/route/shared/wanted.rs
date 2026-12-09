//! 要目录的时候（施工 LW-39，`internal/blueprint/models.md`「怎么走」第二条第 3 条）：目录只在用得到的时候取。用得到的地方
//! 经这里说一声，取不取、什么时候取归核心的后台更新（`miyu-core` 的 `models/refresh.rs`）。核心起来时装上（[`ModelData::
//! on_catalog_wanted`]）；没装的（测试、第一次接入的进程内）说了也没人听。

use std::fmt;
use std::sync::Arc;

use super::ModelData;

/// 为什么要目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogWant {
    /// 要看整份的：打开模型列表（`model.list`）、走供应商设置和第一次接入（`provider.catalog`、`provider.detect`）。手里那份
    /// 旧过 `models.catalog.every` 的取。
    Fresh,
    /// 配置里写的这几个模型（`<供应商>/<模型>`，照字排好）认出了目录里那一家、模型却查不到：同一批没为它取过的补取一次。
    Missing(Vec<String>),
}

/// 听的一方：核心的后台更新。
pub type CatalogWanted = Arc<dyn Fn(CatalogWant) + Send + Sync>;

/// 装上的那一个：`ModelData` 要能打印，闭包打印不出来，只写有。
pub(super) struct Listener(CatalogWanted);

impl fmt::Debug for Listener {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Listener")
    }
}

impl ModelData {
    /// 要目录时告诉 `port`（施工 LW-39）：核心起来时装上，只装一次，再装的不理。
    pub fn on_catalog_wanted(&self, port: CatalogWanted) {
        drop(self.wanted.set(Listener(port)));
    }

    /// 说一声要目录；没装的没人听。只是告诉，不等取完。
    pub fn want_catalog(&self, want: CatalogWant) {
        if let Some(Listener(port)) = self.wanted.get() {
            port(want);
        }
    }
}
