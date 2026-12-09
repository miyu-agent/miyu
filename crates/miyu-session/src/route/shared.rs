//! 核心一份的模型资料（`internal/blueprint/models.md`「在哪」`route/shared.rs`、「怎么走」第二条，施工 8-7）：档案、认原厂的表、
//! 在用的目录、用出来的、供应商的列表。路由每次请求照它查资料，协议的 `model.list` 照它列模型，核心起来时读好交进来，
//! 后台拉到新目录换上。
//!
//! - 目录在写了 `ready` 以后才读完（「起草时定的」第 13 条）：要它的（造会话、载入、`model.list`）先等它（[`ModelData::wait`]）。
//!   都读不了也算读完：目录是空的。
//! - 目录不常驻（施工 V-25 下，`recall.rs`）：起来时换上记下的那份（[`ModelData::recalled`]），合资料只照记下的答，没记过
//!   的、要整份目录的才临时读。没有缓存目录、不知道程序在哪的（测试、`models::routes()`）照旧常驻（[`ModelData::loaded`]）。
//!   「读完」说的是记下的那份读了、版本验过了，或者常驻的整份目录读完了。
//! - 用出来的、供应商的列表是派生数据，在 `state/models/` 下：读的时候坏了当没有（核心起来时 [`read_observed`]），变了
//!   就写（先写临时文件再改名，`miyu_store::generated`），写不成的记一行 `WARN`，内存里照样用。
//! - 池的指针（施工 8-8，`models.md` 第三条第 6 条）：一个池一个，往前走一次（[`ModelData::take`]）写一次
//!   `state/models/pools.json`（[`ModelData::save_pointers`]，在阻塞线程里，拿着指针的锁写：几次写不会把新的盖成旧的）。
//! - 冷却表（施工 8-9，`models.md` 第五条第 2 条）：一个核心一份，只在内存里，另一把锁；`[models.cooldown]` 的规矩也在
//!   这里，核心照配置的变化当场换（[`ModelData::set_cooldown_rules`]）。路由出错时记、挑端点时查，`model.list` 照它说状态。
//! - 两个 GET 的客户端：拉列表的（照环境变量的代理，施工 8-11），探本机的服务的（不走代理：代理不会自动绕过回环，施工
//!   8-11，[`ModelData::local`]）。拉某一家的列表、`provider.test` 照地址挑用哪个（[`ModelData::fetcher_for`]，施工 8-11
//!   补）：地址落在本机的也不走代理，和探本机的服务一样。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

use tokio::sync::{broadcast, watch};

use miyu_http::{Client, is_loopback_url};

use miyu_kernel::time::Timestamp;
use miyu_models::Knowledge;
use miyu_models::catalog::Loaded;
use miyu_models::cooldown::{Cooldowns, Rules};
use miyu_models::logos::Logo;
use miyu_models::matching::Vendors;
use miyu_models::observed::{Learned, ProviderList};
use miyu_models::pools::Pointers;
use miyu_models::profile::Profiles;
use miyu_store::usage::UsageIndex;

use crate::TARGET;

use super::driver_port::DriverPort;
use super::extension::Wires;
use super::quota::Quotas;
use super::retire::{Retirement, Retiring};

mod listing;
mod recall;
mod renamed;
#[cfg(test)]
mod tests;
mod wanted;

pub use listing::{LISTING_CAP, LISTING_FILE, Listed};
pub use recall::{CatalogReader, Holding, RECALL_CAP, RECALL_FILE};
use recall::{Held, Recall};
pub use wanted::{CatalogWant, CatalogWanted, FIRST_CATALOG_WAIT};

/// 核心一份的模型资料。
#[derive(Debug)]
pub struct ModelData {
    profiles: Profiles,
    vendors: Vendors,
    /// 在用的目录：外面一层是「读完了没有」，里面是常驻的整份（读没读成）或者记下的那份（施工 V-25 下）。
    catalog: watch::Sender<Option<Held>>,
    /// 目录不常驻时要的（施工 V-25 下，`recall.rs`）：怎么临时读整份目录、临时读来的那一份、补算和写盘的锁。
    recall: Recall,
    observed: Mutex<Observed>,
    /// 池的指针（施工 8-8）：另一把锁，写盘时拿着它，不挡查资料。
    pointers: Mutex<Pointers>,
    /// 冷却表和 `[models.cooldown]` 的规矩（施工 8-9）：另一把锁，只在内存里。
    cooldowns: Mutex<(Cooldowns, Rules)>,
    /// 用出来的、供应商的列表、池的指针写在哪两处（[`ModelDirs`]）。没有的不写（测试里）。
    dir: Option<ModelDirs>,
    /// 拉供应商的列表用的客户端（`miyu_http::fetcher`）；没有的不拉。
    fetcher: Option<Client>,
    /// 探本机的服务用的客户端（不走代理，施工 8-11）；没有的不探。
    local: Option<Client>,
    /// 用量汇总（施工 8-15）：一次性入口每发出去一次记一笔。核心起来时交进来（[`ModelData::keep_ledger`]）；没有的不记。
    ledger: Mutex<Option<Arc<UsageIndex>>>,
    /// 下架的模型交给谁、正在确认的几个（施工 8-23，`route/retire.rs`）。核心起来时装上（[`ModelData::on_retirement`]）；没装的
    /// 不确认。
    retiring: Mutex<Retiring>,
    /// 扩展提供的模型驱动的通道（施工 MD-2，`route/driver_port.rs`）：核心起来时装上（[`ModelData::on_drivers`]）；没装的扩展驱动
    /// 当用不了。
    drivers: OnceLock<Arc<dyn DriverPort>>,
    /// 要目录时告诉谁（施工 LW-39，`wanted.rs`）：核心起来时装上。
    wanted: OnceLock<wanted::Listener>,
    /// 扩展驱动最近几次报的 `sent`（施工 MD-3，`route/extension/wires.rs`）。
    wires: Mutex<Wires>,
    /// 占位工具给模型看的说明（施工 8-14 补）：档案点名了占位工具的供应商，工具面里缺这几件时补上
    /// （`route/placeholder.rs`）。没读到的（测试、老数据根）是空的，空的不补。
    placeholder_tool: String,
    /// 供应商的图标（施工 8-31）：目录里的编号 → 图标。核心起来时从缓存读回来、拉过以后换上（`miyu-core` 的
    /// `models/logos.rs`）；没有的是空的，头照名字的第一个字画。
    logos: RwLock<Arc<BTreeMap<String, Logo>>>,
    /// 后台拉列表的上一次（施工 V-26）：每一家最近一次在后台去拉的时刻，拉成拉不成都算（[`ModelData::claim_list`]）。只在
    /// 这个进程的内存里，核心重启就清零。
    claimed: Mutex<BTreeMap<String, Instant>>,
    /// 哪几家的列表变了（施工 V-26）：换上的列表和原来的不一样就交一次，订着配置流的连接推 `models.changed`。
    changes: broadcast::Sender<Vec<String>>,
    /// 每一家上一次查的额度（施工 QU-1，`route/quota.rs`）：只在内存里。
    quotas: Quotas,
}

/// 列表变了的通知攒多少条：头掉了队的只少一次刷新，下一次变了照样收到。
const CHANGES: usize = 16;

/// 用出来的、供应商的列表、池的指针：核心起来时从 `state/models/` 读回来的。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Observed {
    /// 用出来的。
    pub learned: Learned,
    /// 供应商的列表：配好的编号 → 列表。
    pub lists: BTreeMap<String, ProviderList>,
    /// 池的指针（施工 8-8）。
    pub pointers: Pointers,
    /// 改过名的供应商（施工 8-34）。
    pub renamed: miyu_models::observed::Renamed,
}

impl ModelData {
    /// 档案、认原厂的表读好了，目录还没读完。用出来的、供应商的列表写进 `dir` 那两处。
    pub fn new(profiles: Profiles, vendors: Vendors, dir: Option<ModelDirs>) -> ModelData {
        ModelData {
            profiles,
            vendors,
            catalog: watch::channel(None).0,
            recall: Recall::default(),
            observed: Mutex::new(Observed::default()),
            pointers: Mutex::new(Pointers::default()),
            cooldowns: Mutex::new((Cooldowns::default(), Rules::default())),
            dir,
            fetcher: None,
            local: None,
            ledger: Mutex::new(None),
            retiring: Mutex::new(Retiring::default()),
            drivers: OnceLock::new(),
            wanted: OnceLock::new(),
            wires: Mutex::default(),
            placeholder_tool: String::new(),
            logos: RwLock::new(Arc::new(BTreeMap::new())),
            claimed: Mutex::new(BTreeMap::new()),
            changes: broadcast::channel(CHANGES).0,
            quotas: Quotas::default(),
        }
    }

    /// 换上一份供应商的图标（施工 8-31）。
    pub fn set_logos(&self, logos: BTreeMap<String, Logo>) {
        *self.logos.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(logos);
    }

    /// 目录里编号 `id` 那一家的图标；没有的没有。
    pub fn logo(&self, id: &str) -> Option<Logo> {
        self.logos
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    /// 一次性入口的用量记进 `ledger`（施工 8-15，`models.md`「怎么走」第九条第 4 条）：核心造家底时交进来，和会话写的是同一份。
    pub fn keep_ledger(&self, ledger: Arc<UsageIndex>) {
        *self.ledger.lock().unwrap_or_else(PoisonError::into_inner) = Some(ledger);
    }

    /// 池的成员回了 404 以后确认完了交给 `port`（施工 8-23）：核心造家底时交进来。
    pub fn on_retirement(&self, port: Arc<dyn Retirement>) {
        self.retiring().port = Some(port);
    }

    /// 扩展提供的模型驱动经 `port` 发（施工 MD-2）：核心造家底时交进来，只装一次，再装的不理。
    pub fn on_drivers(&self, port: Arc<dyn DriverPort>) {
        drop(self.drivers.set(port));
    }

    /// 扩展驱动的通道；没装的没有。
    pub(super) fn drivers(&self) -> Option<Arc<dyn DriverPort>> {
        self.drivers.get().cloned()
    }

    /// 扩展驱动最近几次报的 `sent`（施工 MD-3）。
    pub(super) fn wires(&self) -> MutexGuard<'_, Wires> {
        self.wires.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 额度那一份（施工 QU-1，`route/quota.rs`）。
    pub(super) fn quotas(&self) -> &Quotas {
        &self.quotas
    }

    /// 下架的模型那一份（`route/retire.rs`）。
    pub(super) fn retiring(&self) -> std::sync::MutexGuard<'_, Retiring> {
        self.retiring.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 一次性入口记账的那一份；没交的没有。
    pub(crate) fn ledger(&self) -> Option<Arc<UsageIndex>> {
        self.ledger
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// 同一份，拉供应商的列表用 `client`。
    #[must_use]
    pub fn with_fetcher(mut self, client: Client) -> ModelData {
        self.fetcher = Some(client);
        self
    }

    /// 拉供应商的列表用的客户端；没有的不拉。
    pub fn fetcher(&self) -> Option<&Client> {
        self.fetcher.as_ref()
    }

    /// 照地址 `url` 挑用哪个 GET 客户端（施工 8-11 补，`http.md`「客户端」第 5 条）：回环地址不走代理，用探本机的那个
    /// （没有的退回平时那个）；别的照旧用拉列表的那个。`provider.test`、拉某一家的模型列表都照它挑：地址落在本机时也不该
    /// 被代理挡住，和探本机的服务一样。
    pub fn fetcher_for(&self, url: &str) -> Option<&Client> {
        match is_loopback_url(url) {
            true => self.local.as_ref().or(self.fetcher.as_ref()),
            false => self.fetcher.as_ref(),
        }
    }

    /// 同一份，探本机的服务用 `client`（施工 8-11）：要不走代理的那种（`miyu_http::fetcher(Proxy::Off)`）。
    #[must_use]
    pub fn with_local(mut self, client: Client) -> ModelData {
        self.local = Some(client);
        self
    }

    /// 探本机的服务用的客户端；没有的不探（`provider.detect` 的 `local` 是空的）。
    pub fn local(&self) -> Option<&Client> {
        self.local.as_ref()
    }

    /// 同一份，占位工具给模型看的说明（施工 8-14 补）：核心起来时从资源目录读进来（`resources/core/drivers/placeholder-tool.txt`）。
    #[must_use]
    pub fn with_placeholder_tool(mut self, text: String) -> ModelData {
        self.placeholder_tool = text;
        self
    }

    /// 占位工具给模型看的说明；没读到的（测试、老数据根）是空的，空的不补。
    pub fn placeholder_tool(&self) -> &str {
        &self.placeholder_tool
    }

    /// 目录读完了（读没读成都算），常驻：连同读好的用出来的、供应商的列表一起换上，等着的都放行。
    pub fn loaded(&self, catalog: Option<Loaded>, mut observed: Observed) {
        *self.pointers() = std::mem::take(&mut observed.pointers);
        *self.lock() = observed;
        self.catalog
            .send_replace(Some(Held::Full(catalog.map(Arc::new))));
    }

    /// 后台拉到了新目录：换上。会话下一次查资料就用它（新会话当场用，开着的会话下一个回合）。不常驻的（施工 V-25 下）照它把
    /// 记下的键全部重算、原子地换上新的一份、写盘，新目录随后放掉；`of` 是新目录的版本串（和记下的那份同一个算法），算不出来的
    /// 从此改成常驻这一份（版本对不上就认不出记下的是哪一份）。
    pub fn replace_catalog(&self, catalog: Loaded, of: Option<String>) {
        let held = self.catalog.borrow().clone();
        match (held, of) {
            (Some(Held::Recalled(current)), Some(of)) => {
                self.swap_refreshed(&current, catalog, &of);
                // 新目录只借来重算，放掉了：还给系统（23 F3）。
                miyu_heap::trim();
            }
            // 没拉过目录、拉到了第一份（施工 LW-39）：照重启以后的样子改成不常驻，整份目录不留。
            (Some(Held::Full(None)), Some(of)) if self.can_recall() => self.adopt(catalog, &of),
            _ => {
                self.catalog
                    .send_replace(Some(Held::Full(Some(Arc::new(catalog)))));
            }
        }
    }

    /// 等目录读完：常驻的整份目录读完（读没读成都算），或者不常驻的记下的那份读了、版本验过了（施工 V-25 下）。
    pub async fn wait(&self) {
        let mut receiver = self.catalog.subscribe();
        // 发的一方就是自己，`wait_for` 只会因为它没了出错：那时也不用等了。
        if receiver.wait_for(Option::is_some).await.is_err() {
            tracing::warn!(target: TARGET, "model data dropped while waiting");
        }
    }

    /// 目录读完了（同 [`ModelData::wait`]，施工 8-18）：配置服务查思考强度的档位以前看它，读完以前不查。
    pub fn is_loaded(&self) -> bool {
        self.catalog.borrow().is_some()
    }

    /// 整份目录：常驻的就是那一份；不常驻的临时读一份（[`ModelData::hold`]，慢，在阻塞线程里调），借完放掉。还没读完、
    /// 都读不了的没有。
    pub fn catalog(&self) -> Option<Arc<Loaded>> {
        self.hold().into_catalog()
    }

    /// 借着手头的资料做一件事：用出来的、列表的锁拿着，做完就放开，别在里面等。配置里写过、真问过的用它（路由、回合开始、池的
    /// 成员、配置检查）：不常驻时没记过的临时读整份目录、记下（施工 V-25 下）。`work` 可能做两遍、作废的那一遍看到的是没有
    /// 目录时的答：只放查资料的纯活，别在里面断言（见 `recall.rs` 的 `asking`）。
    /// [`Knowledge::catalog`] 不常驻时是空的：要整份目录的用 [`ModelData::with_holding`]。
    pub fn with<R>(&self, work: impl FnMut(&Knowledge<'_>) -> R) -> R {
        self.asking(true, work)
    }

    /// 同 [`ModelData::with`]，只是没记过的不记：临时问一句的用它（`provider.test` 试一家还没写进配置的）。
    pub fn with_once<R>(&self, work: impl FnMut(&Knowledge<'_>) -> R) -> R {
        self.asking(false, work)
    }

    /// 档案。
    pub fn profiles(&self) -> &Profiles {
        &self.profiles
    }

    /// 记下用出来的窗口：比手头的小才记，记了写盘、记一行 `INFO learned window`（第二条第 9 条）。
    pub fn learn(&self, provider: &str, model: &str, window: u64, at: Timestamp) {
        let mut observed = self.lock();
        if !observed.learned.learn(provider, model, window, at) {
            return;
        }
        tracing::info!(target: TARGET, provider, model, window, "learned window");
        let text = observed.learned.to_json();
        drop(observed);
        self.write(Shelf::State, "learned.json", &text);
    }

    /// 编号 `provider` 的列表什么时候拉的；没拉过的没有。
    pub fn list_fetched(&self, provider: &str) -> Option<Timestamp> {
        self.lock().lists.get(provider).map(|list| list.fetched)
    }

    /// 换上 `provider` 这一家新拉的列表，写盘。列出来的模型和原来的不一样（原来没有的也算），交一次「这一家变了」（施工
    /// V-26，[`ModelData::list_changes`]）：只差拉的时刻的不算。拉不成的不走到这里，旧的列表照旧用。
    pub fn set_list(&self, provider: &str, list: ProviderList) {
        let text = list.to_json();
        let previous = self.lock().lists.insert(provider.to_string(), list.clone());
        self.write(Shelf::Cache, &format!("providers/{provider}.json"), &text);
        if previous.is_none_or(|previous| previous.models != list.models) {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "没有订着的就没人收，照常往下走"
            )]
            let _ = self.changes.send(vec![provider.to_string()]);
        }
    }

    /// 订「哪几家的列表变了」（施工 V-26）：配置流的转发任务订，推 `models.changed`。
    pub fn list_changes(&self) -> broadcast::Receiver<Vec<String>> {
        self.changes.subscribe()
    }

    /// 后台要拉 `provider` 这一家的列表（施工 V-26）：上一次在后台拉离现在不到 `every` 的不拉，交回假；不然记下这一刻、交回
    /// 真。拉成拉不成都算拉过：拉不到的一家不会每问一次就去拉一次。人要的（`model.list` 带 `refresh`）、池的成员判下架的
    /// 不经这里，照旧当场拉。
    pub fn claim_list(&self, provider: &str, every: Duration) -> bool {
        let now = Instant::now();
        let mut claimed = self.claimed.lock().unwrap_or_else(PoisonError::into_inner);
        if claimed
            .get(provider)
            .is_some_and(|at| now.saturating_duration_since(*at) < every)
        {
            return false;
        }
        claimed.insert(provider.to_string(), now);
        true
    }

    /// 池 `pool` 有 `count` 个成员：这一次取第几个，指针往前走一个（施工 8-8，[`Pointers::take`]）。只改内存：写盘由调的一方
    /// 另在阻塞线程里叫 [`ModelData::save_pointers`]。
    pub fn take(&self, pool: &str, count: usize) -> usize {
        self.pointers().take(pool, count)
    }

    /// 把池的指针写进 `state/models/pools.json`（在阻塞线程里调）：拿着指针的锁写，写的总是这一刻最新的。
    pub fn save_pointers(&self) {
        let pointers = self.pointers();
        self.write(Shelf::State, "pools.json", &pointers.to_json());
    }

    /// 换上 `[models.cooldown]` 的规矩（施工 8-9）：核心起来时、配置换了时当场换，下一次出错用新的。
    pub fn set_cooldown_rules(&self, rules: Rules) {
        self.cooldowns().1 = rules;
    }

    /// 借着冷却表和这时的规矩做一件事（施工 8-9）：锁拿着，做完就放开，别在里面等。
    pub fn cooldown<R>(&self, work: impl FnOnce(&mut Cooldowns, &Rules) -> R) -> R {
        let mut held = self.cooldowns();
        let (table, rules) = &mut *held;
        work(table, rules)
    }

    fn cooldowns(&self) -> MutexGuard<'_, (Cooldowns, Rules)> {
        self.cooldowns
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock(&self) -> MutexGuard<'_, Observed> {
        self.observed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pointers(&self) -> MutexGuard<'_, Pointers> {
        self.pointers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 写 `shelf` 那一处下的 `name`。写不成的记一行，内存里照样用：丢了重新学、重新拉。
    fn write(&self, shelf: Shelf, name: &str, text: &str) {
        let Some(dirs) = &self.dir else {
            return;
        };
        let path = name
            .split('/')
            .fold(dirs.of(shelf).to_path_buf(), |path, part| path.join(part));
        if let Err(error) = miyu_store::generated::write_inside(&path, text.as_bytes()) {
            tracing::warn!(target: TARGET, file = name, error = %error, "model data not written");
        }
    }
}

/// 路由写东西的两处（施工 FH-2，设计 `55-数据根仿FHS.md`）：`state` 放用出来的（学到的上下文窗口、池的指针、供应商改名），
/// 丢了要重新学；`cache` 放拉到的（供应商的模型列表、目录答的记录），能重新拉。位置照 `DataRoot::model_state`、
/// `DataRoot::model_cache`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDirs {
    /// 用出来的。
    pub state: PathBuf,
    /// 拉到的。
    pub cache: PathBuf,
}

impl ModelDirs {
    /// 两处放在同一个目录 `dir` 里（测试照它造；FH-3 以前数据根里也是同一个 `state/models/`）。
    pub fn in_one(dir: PathBuf) -> ModelDirs {
        ModelDirs {
            state: dir.clone(),
            cache: dir,
        }
    }

    /// `shelf` 那一处。
    fn of(&self, shelf: Shelf) -> &Path {
        match shelf {
            Shelf::State => &self.state,
            Shelf::Cache => &self.cache,
        }
    }
}

/// 写在 [`ModelDirs`] 的哪一处。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shelf {
    /// 用出来的。
    State,
    /// 拉到的。
    Cache,
}

/// 读 `dirs` 两处下的用出来的、供应商的列表、池的指针（在阻塞线程里调）：没有的、读不了的、坏的当没有，坏的记一行 `WARN`。
pub fn read_observed(dirs: &ModelDirs) -> Observed {
    let read = |path: &Path| std::fs::read_to_string(path).ok();
    let dir = &dirs.state;
    let learned = read(&dir.join("learned.json"))
        .and_then(|text| warn_if_broken(Learned::parse(&text)))
        .unwrap_or_default();
    let mut lists = BTreeMap::new();
    if let Ok(entries) = std::fs::read_dir(dirs.cache.join("providers")) {
        for entry in entries.flatten() {
            let path = entry.path();
            let id = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".json"));
            let (Some(id), Some(text)) = (id, read(&path)) else {
                continue;
            };
            if let Some(list) = warn_if_broken(ProviderList::parse(&text)) {
                lists.insert(id.to_string(), list);
            }
        }
    }
    let pointers = read(&dir.join("pools.json"))
        .and_then(|text| warn_if_broken(Pointers::parse(&text)))
        .unwrap_or_default();
    Observed {
        learned,
        lists,
        pointers,
        renamed: renamed::read(read(&dir.join("renamed.json"))),
    }
}

/// 坏了的记一行，当没有。
fn warn_if_broken<T>(read: Result<T, String>) -> Option<T> {
    read.map_err(|error| tracing::warn!(target: TARGET, error = %error, "model data unreadable"))
        .ok()
}
