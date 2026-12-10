//! 回合的配置（`internal/blueprint/config.md`「怎么走」第八条第 3 条，G7，施工 8-4）：会话 actor 在记下 `turn.started` 以后、
//! 跑回合开始的挂接点那一刻，从 [`Configs`] 取当前的配置，照会话这时的目录读一次项目配置、合上，得到这一轮的配置。这一轮
//! 的每一次请求（出错再来、压缩的摘要请求也算）都照它；回合之间改的，下一轮才用上。
//!
//! 配置服务在端点（更高一层），会话不反过来引用它：端点每换一次最终值，往 `tokio::sync::watch` 里放一份
//! [`ConfigSource`]，会话从里面取。不开回合的请求（手动压缩、清空单开的那一轮、回顾、起标题）照上一轮的；造会话、载入时
//! 先取一份。
//!
//! 取之前先对一次盘（施工 CR-1，[`ConfigReread`]）：端点交进来的口子让配置服务把几份文件重读一遍，手改了、监视还没交出去的
//! 当场换上，再从 `watch` 里取。
//!
//! 这一轮的配置连同取密钥的办法一起冻结（[`Turn`]，施工 8-6）：路由照它挑供应商、照 `{ secret }`、`{ env }` 取 key，回合
//! 之间换了的 key 下一轮才用上（`config.md` 第九条第 8 条）。

use std::sync::Arc;

use tokio::sync::watch;

use miyu_config::Layer;
use miyu_config::merge::Resolved;
use miyu_config::secret::{Reference, Secret};

use crate::blocking::blocking;

/// 一份配置：不算项目配置的最终值，和照一个目录带上项目配置再合一次的办法。端点的配置服务实现它。
pub trait ConfigSource: Send + Sync + std::fmt::Debug {
    /// 带上目录 `dir`（头报的写法）的项目配置合出来的最终值：信任着的才算，没有的和不算项目配置的一样。要读磁盘，会话
    /// actor 在阻塞线程里调。
    fn with_project(&self, dir: &str) -> Resolved;

    /// 照引用取一个密钥（施工 8-6）：`{ secret }` 照密钥文件，`{ env }` 照核心的环境。没设的、设成空的是空的。
    fn secret(&self, reference: &Reference) -> Option<Secret>;

    /// 包 `package` 自己的配置项的最终值（施工 PS-1，[`miyu_tool::SettingsPort::package`]）：键去掉这个包的配置前缀，密钥照引用解成
    /// 真值，没设的不放；不带项目配置。没有配置项的包、不认包的（测试里不变的配置）是空的。
    fn package_settings(
        &self,
        package: &str,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        let _ = package;
        None
    }

    /// 一层的配置是哪份文件，数据根里的相对路径（施工 8-15）：手写的价格记进 `cost.source` 时照它写
    /// （`config:<文件>:<行>`），和 `model.list` 的来源同一份。不认数据根的（测试里不变的配置）写层的名字。
    fn file(&self, layer: Layer) -> String {
        layer.as_str().to_string()
    }
}

/// 当前的配置：配置服务换一次，这里就是新的一份。
pub type Configs = watch::Receiver<Arc<dyn ConfigSource>>;

/// 取配置之前先对一次盘的口子（施工 CR-1，`internal/blueprint/config.md`「怎么走」第八条第 3 条）：端点造会话、载入时交进来，
/// 调它就是让配置服务把配置文件、信任的记录、密钥文件各重读一遍，变了的换上、交进 [`Configs`]。监视要等一份文件 200 毫秒
/// 没有新的变动了才交出去，存盘以后紧接着开的回合靠它照新的。要读磁盘、拿配置服务的锁：只在阻塞线程里调。
#[derive(Clone)]
pub struct ConfigReread(pub Arc<dyn Fn() + Send + Sync>);

impl std::fmt::Debug for ConfigReread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConfigReread")
    }
}

/// 一轮的配置：回合开始时冻结的那一份。
pub type TurnConfig = Arc<Turn>;

/// 冻结的一轮：最终值，和取密钥的那一份配置（配置服务换上的每一份都是不变的，拿着它就是冻结了）。
#[derive(Debug)]
pub struct Turn {
    /// 带上项目配置合出来的最终值。
    pub resolved: Resolved,
    /// 取密钥的那一份。
    source: Arc<dyn ConfigSource>,
    /// 配置服务这一刻的那一份（施工 PS-1）：包自己的配置项照它现取，不冻结。自己造的一轮（[`Turn::new`]）没有，照 `source`。
    live: Option<Configs>,
}

impl Turn {
    /// 冻结一份：最终值 `resolved`，key 照 `source` 取（施工 8-20：一次性调用照这一刻不算项目配置的最终值，端点交进来）。
    pub fn new(resolved: Resolved, source: Arc<dyn ConfigSource>) -> Turn {
        Turn {
            resolved,
            source,
            live: None,
        }
    }

    /// 照引用取一个密钥：这一轮开始时的那一份。
    pub fn secret(&self, reference: &Reference) -> Option<Secret> {
        self.source.secret(reference)
    }

    /// 一层的配置是哪份文件（施工 8-15，[`ConfigSource::file`]）。
    pub fn file(&self, layer: Layer) -> String {
        self.source.file(layer)
    }
}

/// 工具读这一轮的配置（施工 N-2 下，`miyu_tool::SettingsPort`）：派出去的每一次调用都带着这一份。
impl miyu_tool::SettingsPort for Turn {
    fn values(&self) -> miyu_config::Values {
        self.resolved.values()
    }

    fn secret(&self, reference: &Reference) -> Option<Secret> {
        Turn::secret(self, reference)
    }

    /// 包自己的配置项（施工 PS-1）：照配置服务这一刻的那一份，回合中途改了的下一次调用就换。
    fn package(&self, package: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
        let now = match &self.live {
            Some(live) => Arc::clone(&*live.borrow()),
            None => Arc::clone(&self.source),
        };
        now.package_settings(package)
    }
}

/// 一份不变的配置：没有配置服务的时候（测试里、自己造的会话），全是 `resolved`，一个密钥都取不到。
pub fn fixed(resolved: Resolved) -> Configs {
    fixed_with(resolved, Vec::new())
}

/// 同 [`fixed`]，另带几个取得到的密钥：引用和它的值（测试里配供应商的 key 用）。
pub fn fixed_with(resolved: Resolved, secrets: Vec<(Reference, Secret)>) -> Configs {
    let source: Arc<dyn ConfigSource> = Arc::new(Fixed(resolved, secrets));
    watch::channel(source).1
}

/// 不变的一份：不看目录。
struct Fixed(Resolved, Vec<(Reference, Secret)>);

impl std::fmt::Debug for Fixed {
    /// 密钥不印。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Fixed")
            .field(&self.0)
            .finish_non_exhaustive()
    }
}

impl ConfigSource for Fixed {
    fn with_project(&self, _: &str) -> Resolved {
        self.0.clone()
    }

    fn secret(&self, reference: &Reference) -> Option<Secret> {
        self.1
            .iter()
            .find(|(written, _)| written == reference)
            .map(|(_, secret)| secret.clone())
    }
}

/// 一个会话手里的配置：从哪取、取之前怎么对盘（没交的不对），和这一轮的那一份。
pub(crate) struct Turning {
    configs: Configs,
    reread: Option<ConfigReread>,
    current: TurnConfig,
}

impl Turning {
    /// 造会话、载入时先照目录 `dir` 取一份：回合开始以前的请求（手动压缩、回顾）也有配置用。
    pub(crate) async fn start(
        configs: Configs,
        reread: Option<ConfigReread>,
        dir: String,
    ) -> Turning {
        let current = take(&configs, reread.as_ref(), dir).await;
        Turning {
            configs,
            reread,
            current,
        }
    }

    /// 这一轮的配置。
    pub(crate) fn current(&self) -> &TurnConfig {
        &self.current
    }

    /// 照会话这时的目录 `dir` 取一份这一刻的，不换这一轮的（施工 MC-1：换了模型还没开回合的，照它预演给头看）。
    pub(crate) async fn peek(&self, dir: String) -> TurnConfig {
        take(&self.configs, self.reread.as_ref(), dir).await
    }

    /// 回合开始了：照会话这时的目录 `dir` 换一份新的。
    pub(crate) async fn turn(&mut self, dir: String) {
        self.current = take(&self.configs, self.reread.as_ref(), dir).await;
    }
}

/// 先照 `reread` 对一次盘，再从 `configs` 取当前的一份，照目录 `dir` 带上项目配置：读磁盘的几步都在阻塞线程里做。对盘换上的
/// 那一份在它返回时已经在 `configs` 里了（配置服务换上时当场放进去），所以对完盘再取。
async fn take(configs: &Configs, reread: Option<&ConfigReread>, dir: String) -> TurnConfig {
    let (configs, reread) = (configs.clone(), reread.cloned());
    blocking(move || {
        if let Some(reread) = reread {
            (reread.0)();
        }
        let source = Arc::clone(&*configs.borrow());
        let live = Some(configs);
        let resolved = source.with_project(&dir);
        Arc::new(Turn {
            resolved,
            source,
            live,
        })
    })
    .await
}

#[cfg(test)]
mod tests;
