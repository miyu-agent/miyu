//! 要目录的时候（施工 LW-39，`internal/blueprint/models.md`「怎么走」第二条第 3 条）：目录只在用得到的时候取。用得到的地方
//! 经这里说一声，取不取、什么时候取归核心的后台更新（`miyu-core` 的 `models/refresh.rs`）。核心起来时装上（[`ModelData::
//! on_catalog_wanted`]）；没装的（测试、第一次接入的进程内）说了也没人听。

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use super::ModelData;
use super::recall::Held;

/// 为什么要目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogWant {
    /// 要看整份的：打开模型列表（`model.list`）、走供应商设置和第一次接入（`provider.catalog`、`provider.detect`）。手里那份
    /// 旧过 `models.catalog.every` 的取。
    Fresh,
    /// 配置里写的这几个模型（`<供应商>/<模型>`，照字排好）在目录里查不到（认不出的本机的服务不算，施工 LW-39 补）：
    /// 同一批没为它取过的补取一次，取过的记在缓存的 `meta` 里，重启也不再取。
    Missing(Vec<String>),
    /// 人点了刷新（`model.list` 带 `refresh`，施工 LW-39 补）：不看 `every` 取一次，上次取到不到一分钟的不取（防连点）。
    /// 要的一方等这一次处理完再答（[`ModelData::want_catalog_now`]）。
    Now,
}

/// 手里一份目录都没有时，打开模型列表、第一次接入最多等后台取多久（施工 LW-39）：取一次的总时限是 60 秒，等不了那么久；
/// 离线的取不到马上就交回，正常的网络下 0.7 MB 几秒内取完。
pub const FIRST_CATALOG_WAIT: Duration = Duration::from_secs(20);

/// 听的一方：核心的后台更新。
pub type CatalogWanted = Arc<dyn Fn(CatalogWant) + Send + Sync>;

/// 装上的那一个，和它每处理完一次要目录就加一的计数（等着的照它往下走）。`ModelData` 要能打印，闭包打印不出来，只写有。
pub(super) struct Listener(CatalogWanted, watch::Sender<u64>);

impl fmt::Debug for Listener {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Listener")
    }
}

impl ModelData {
    /// 要目录时告诉 `port`（施工 LW-39）：核心起来时装上，只装一次，再装的不理。
    pub fn on_catalog_wanted(&self, port: CatalogWanted) {
        drop(self.wanted.set(Listener(port, watch::channel(0).0)));
    }

    /// 说一声要目录；没装的没人听。只是告诉，不等取完。
    pub fn want_catalog(&self, want: CatalogWant) {
        if let Some(Listener(port, _)) = self.wanted.get() {
            port(want);
        }
    }

    /// 同 [`ModelData::want_catalog`]；手里一份目录都没有的（全新安装、一直离线，施工 LW-39 起安装包不带目录）再等这一次处理完
    /// （取到了、取不到、不该取），最多等 `limit`：打开模型列表、第一次接入时有目录可列。人点了刷新的（[`CatalogWant::Now`]，
    /// 施工 LW-39 补）有目录也等，答的就是新取的。别的有目录的、没装的不等。
    ///
    /// 等的是后台更新处理完下一件：它一件件照说的先后处理，前面还排着别的（起来时的补取）时可能早一件醒，照手里的答。
    pub async fn want_catalog_now(&self, want: CatalogWant, limit: Duration) {
        let Some(Listener(port, handled)) = self.wanted.get() else {
            return;
        };
        let asked = want == CatalogWant::Now;
        if self.has_catalog() && !asked {
            port(want);
            return;
        }
        let mut handled = handled.subscribe();
        let mut catalog = self.catalog.subscribe();
        port(want);
        let waited = tokio::time::timeout(limit, async {
            // 点了刷新的不看手里有没有：有目录时 `wait_for` 当场就回。
            if asked {
                drop(handled.changed().await);
                return;
            }
            tokio::select! {
                _ = handled.changed() => {}
                _ = catalog.wait_for(present) => {}
            }
        })
        .await;
        drop(waited);
    }

    /// 后台更新处理完一次要目录（施工 LW-39）：等着的往下走。
    pub fn catalog_want_handled(&self) {
        if let Some(Listener(_, handled)) = self.wanted.get() {
            handled.send_modify(|count| *count += 1);
        }
    }

    /// 等到手里有目录（施工 LW-39）：供应商的图标照目录拉，全新安装、一直离线的先等目录。已经有的马上交回。
    pub async fn catalog_arrived(&self) {
        let mut catalog = self.catalog.subscribe();
        // 发的一方就是自己，`wait_for` 只会因为它没了出错：那时也不用等了。
        drop(catalog.wait_for(present).await);
    }

    /// 手里有没有目录：常驻的整份、不常驻的记下的那份都算。
    pub fn has_catalog(&self) -> bool {
        present(&self.catalog.borrow())
    }
}

/// 有目录：常驻的整份读成了，或者不常驻（不常驻的一定是读到过一份）。
fn present(held: &Option<Held>) -> bool {
    matches!(held, Some(Held::Full(Some(_)) | Held::Recalled(_)))
}
