//! 配置清单（`internal/blueprint/config.md`「怎么走」第一、二条，施工 8-1、8-2）：各模块在自己的 crate 里声明自己的几项，
//! 这里登记成一张表；核心起来时读配置（[`read`]），照最终值定运行日志的级别（[`log_level`]），再生成两份 JSON Schema
//! 和参考文件，放在 `state/config/`（[`generate`]）。
//!
//! 生成的三份是派生的：一样的不重写，写不成的记一条 `WARN config schema not written`，照样起来，缺了只是编辑器没有
//! 补全。字照 `ui.language` 的最终值，`auto` 的照核心所在系统的语言。
//!
//! 运行中配置换了（施工 8-4，[`follow()`]）：`log.level` 变了当场换级别，`ui.language` 变了照新的语言重写这三份；装卸
//! 软件包以后配置清单变了也重写（施工 F-5 补）。

use std::path::Path;

use miyu_config::merge::Origin;
use miyu_config::package::Manifest;
use miyu_config::{Item, Layer, Missing, Values, Words, reference, schema};
use miyu_endpoint::config::{Config, Environment, Left};
use miyu_endpoint::settings::{
    CommandSettings, EXTERNAL_BINDINGS, PermissionSettings, PersonaSettings, PresetSettings,
    SOURCE_FEEDS, SourceSettings, TerminalSettings, UiSettings,
};
use miyu_log::settings::LogSettings;
use miyu_log::{Guard, Level, Levels};
use miyu_models::settings::{
    AuthCooldown, CatalogSettings, ModelSettings, PoolSettings, PriceSettings, ProviderSettings,
    QuotaCooldown, QuotaSettings, RateLimitedCooldown, RetryableCooldown, UsageSettings,
    UseSettings,
};
use miyu_session::settings::{
    CompactionSettings, ConfirmSettings, JobSettings, MemorySettings, ProfileSettings, ShowSettings,
};
use miyu_store::generated;
use miyu_store::human::Human;
use miyu_store::packages::Found;
use miyu_store::resources::ResourceRoot;
use miyu_store::root::DataRoot;

/// 运行日志的目标（`config.md`「出错」）。
const TARGET: &str = "miyu::config";

/// 登记的模块，照这个先后，一个模块里照声明的先后。加一个模块只加一行。设置页的页照第一次出现的先后排：通用、界面、
/// 权限、模型、高级（施工 8-2、8-3、8-6）；模型那一页先「用途」、再「供应商」、再「目录」（施工 8-7），「池」排在「用途」
/// 后面（施工 8-8；「挡位」8-8 补去掉了），「冷却」排在「目录」后面（施工 8-9）；高级那一页先「压缩」再「运行日志」（施工
/// 6-11 上）。施工 O-8 到 O-20 最后还有通讯平台的桥的几项（`OnebotSettings`）：O-20 挪进桥自己的清单 `[settings]`
/// （`internal/blueprint/onebot.md` 第一条「软件包清单」），在「软件包」那一页。
const MODULES: [&[Item]; 41] = [
    UiSettings::ITEMS,
    PersonaSettings::ITEMS,
    PresetSettings::ITEMS,
    UsageSettings::ITEMS,
    TerminalSettings::ITEMS,
    miyu_session::loading::ITEMS,
    miyu_session::switches::ITEMS,
    CommandSettings::ITEMS,
    ProfileSettings::ITEMS,
    PermissionSettings::ITEMS,
    EXTERNAL_BINDINGS,
    UseSettings::ITEMS,
    PoolSettings::ITEMS,
    miyu_models::settings::FIXED_POOL_ITEMS,
    ProviderSettings::ITEMS,
    ModelSettings::ITEMS,
    PriceSettings::ITEMS,
    QuotaSettings::ITEMS,
    CatalogSettings::ITEMS,
    RateLimitedCooldown::ITEMS,
    RetryableCooldown::ITEMS,
    AuthCooldown::ITEMS,
    QuotaCooldown::ITEMS,
    CompactionSettings::ITEMS,
    JobSettings::ITEMS,
    MemorySettings::ITEMS,
    ShowSettings::ITEMS,
    NET[0],
    NET[1],
    NET[2],
    NET[3],
    NET[4],
    NET[5],
    NET[6],
    NET[7],
    SourceSettings::ITEMS,
    SOURCE_FEEDS,
    crate::serve::CoreSettings::ITEMS,
    LogSettings::ITEMS,
    // 确认的倒计时：「高级」那一页「权限」一组（施工 UX-2，2026-12-05 项目主人定去掉「隐私与安全」那一页；那一页原来排在「用户」下面，
    // 私密目录、受保护的命令两组施工 PV-RM、SEC-8 先后去掉，只剩这一项）。页照先出现的项排，挪到这里「高级」页的位置不变。
    ConfirmSettings::ITEMS,
    // 读别的目录里的技能（施工 PT-2 外）：「高级」那一页最后一组。
    miyu_store::skills::external::ITEMS,
];

/// 联网这个内置包的几组（施工 N-2 下、N-3 上、MB-2）：「联网服务」，要 key 的几家的 key、SearXNG 的地址，内部域名。cargo 开关 `net`
/// 关着的核心没有这个包，也没有这几项。
#[cfg(feature = "net")]
const NET: [&[Item]; 8] = miyu_net::ITEMS;
#[cfg(not(feature = "net"))]
const NET: [&[Item]; 8] = [&[]; 8];

/// 核心替内置包声明的配置项（施工 F-4，设计 `30-插件框架.md` 第七节）：包的编号和它的几项。它们照样在 [`MODULES`] 里（包没装
/// 的也照样认，写了不报不认识），包没装的设置页不画（[`Packaged::all`]）。
const OWNED: [(&str, &[Item]); 10] = [
    (miyu_memory::PACKAGE, MemorySettings::ITEMS),
    ("base-show", ShowSettings::ITEMS),
    (crate::packages::NET, NET[0]),
    (crate::packages::NET, NET[1]),
    (crate::packages::NET, NET[2]),
    (crate::packages::NET, NET[3]),
    (crate::packages::NET, NET[4]),
    (crate::packages::NET, NET[5]),
    (crate::packages::NET, NET[6]),
    (crate::packages::NET, NET[7]),
];

/// 软件包的配置项和读成了的清单（施工 9-1 下，`packages.md`「配置项」）：核心起来时照清单拼好一次，读配置、生成 Schema
/// 和参考文件时并进去。
#[derive(Debug, Clone, Default)]
pub struct Packaged {
    /// 包的配置项，接在登记的后面。
    pub items: Vec<Item>,
    /// 读成了的清单：编号和样子，配置项的名字、说明照它。
    pub manifests: Vec<(String, Manifest)>,
    /// 核心替它声明了配置项、这台机器上又没装的内置包（施工 F-4）。
    pub absent: Vec<&'static str>,
}

impl Packaged {
    /// 照两层清单拼：编号撞了核心自己的模块的，那一份改报 `settings_taken`（[`miyu_endpoint::packages::settle`]）。程序不在
    /// `miyu` 旁边的扩展、小程序当没装，配置项不进（施工 F-6 上）。
    pub fn of(found: &mut [Found]) -> Packaged {
        Packaged::with(found, &|one| !miyu_endpoint::packages::absent(one))
    }

    /// 照发行包的样子拼：程序都在 `miyu` 旁边（施工 F-6 上）。生成配置的样本、测出厂的清单用：不照跑的这台机器。核心自己只有
    /// 测试用，终端仓库的测试也用它拼出厂的配置项（施工 FX-7 恢复成正式接口：施工 AU-P1d 只查了核心仓库）。
    pub fn as_released(found: &mut [Found]) -> Packaged {
        Packaged::with(found, &|_| true)
    }

    /// 同 [`Packaged::of`]，程序在不在照 `present` 认。
    fn with(found: &mut [Found], present: &dyn Fn(&Found) -> bool) -> Packaged {
        let items = miyu_endpoint::packages::settle_with(found, &items(), present);
        let manifests = manifests(found);
        let absent = OWNED
            .iter()
            .map(|(package, _)| *package)
            .filter(|package| !miyu_endpoint::packages::is_installed(found, package))
            .collect();
        Packaged {
            items,
            manifests,
            absent,
        }
    }

    /// 登记的全部配置项，接上包的。核心替没装的内置包声明的那几项照样在，只是设置页不画（施工 F-4）。
    pub fn all(&self) -> Vec<Item> {
        let hidden: Vec<&str> = OWNED
            .iter()
            .filter(|(package, _)| self.absent.contains(package))
            .flat_map(|(_, items)| items.iter().map(|item| item.key))
            .collect();
        let searched = self.search_sources();
        // 扩展提供的模型驱动（施工 MD-1，清单 `[[driver]]`）加进「一家供应商的驱动」的选项：`<包>/<驱动名>`。
        let drivers: Vec<String> = self
            .manifests
            .iter()
            .flat_map(|(id, manifest)| manifest.drivers.iter().map(|driver| driver.reference(id)))
            .collect();
        items()
            .into_iter()
            .map(|mut item| {
                if hidden.contains(&item.key) {
                    item.ui.hidden = true;
                }
                miyu_config::driver_ref::with_installed(&searched(item), &drivers)
            })
            .chain(self.items.iter().cloned())
            .collect()
    }

    /// 扩展声明的搜索来源（施工 N-5，清单 `[[search]]`）加进「联网服务」的选项：`<包>/<编号>`。联网包没编进来的不加。
    fn search_sources(&self) -> impl Fn(Item) -> Item {
        let extra: Vec<String> = self
            .manifests
            .iter()
            .flat_map(|(id, manifest)| manifest.search.iter().map(|source| source.option(id)))
            .collect();
        move |item: Item| {
            #[cfg(feature = "net")]
            let item = miyu_net::with_extension_sources(&item, &extra);
            #[cfg(not(feature = "net"))]
            let _ = &extra;
            item
        }
    }
}

/// 登记的全部配置项。核心起来时合成一次，之后不变。
pub fn items() -> Vec<Item> {
    MODULES
        .iter()
        .flat_map(|items| items.iter().cloned())
        .collect()
}

/// 生成的两份的文件名，和 [`render`] 交回的先后一样：配置的 Schema、参考文件。
pub const FILES: [&str; 2] = ["config.schema.json", "reference.toml"];

/// 照清单 `items`、字 `words` 生成的两份，先后照 [`FILES`]。系统配置的 Schema 只有能放进系统配置的项，参考文件是全部。
pub fn render(items: &[Item], words: &dyn Words) -> [Result<String, Missing>; 2] {
    [
        schema::render(items, Layer::System, words),
        reference::render(items, words),
    ]
}

/// 核心起来时读配置（第二条第 1 条）：配置、信任的记录、密钥文件（施工 8-5），照登记的
/// 全部清单认，带 `env` 的项、`{ env = … }` 照进程的环境变量。`home` 是系统的家目录。读不进来不影响起不起得来：有问题的每份记一条 `WARN`。
/// 已经卸掉的包留下的设置项（`left`，施工 PK-5补）不报不认识。
pub fn read(root: &DataRoot, home: Option<&Path>, packaged: &Packaged, left: Left) -> Config {
    Config::load_leaving(root, home, (packaged.all(), left), Environment::process())
}

/// 读完配置，照 `log.level` 的最终值换运行日志的级别（第二条第 7 条，`log.md`）：`MIYU_LOG` 设了、读得懂的照它（装日志时
/// 就照它了），读不懂的记一条 `WARN MIYU_LOG not understood, using config`，照配置。再记一条 `INFO log level`：级别和
/// 从哪来（`env`、`config`、`default`）。`from_env` 是装日志时读的 `MIYU_LOG`。
pub fn log_level(config: &Config, from_env: &Level, log: &Guard) {
    if let Some(unknown) = &from_env.unknown {
        tracing::warn!(
            target: TARGET,
            value = %unknown,
            "MIYU_LOG not understood, using config"
        );
    }
    set_level(config, &log.levels());
}

/// 照 `config` 里 `log.level` 的最终值换级别，记一条 `INFO log level`：级别和从哪来。
fn set_level(config: &Config, levels: &Levels) {
    let resolved = config.resolved();
    let settings = LogSettings::from(&resolved.values());
    let from = match resolved.get("log.level").map(|(_, origin)| origin) {
        Some(Origin::Env(_)) => "env",
        Some(Origin::File { .. }) => "config",
        _ => "default",
    };
    let filter = miyu_log::level(Some(&settings.level)).filter;
    levels.set(filter);
    // 内存账跟着级别开关（施工 ML-1）：到了 `debug` 才记。
    crate::memlog::follow_level(filter);
    tracing::info!(target: TARGET, level = %settings.level, from, "log level");
}

/// 读成了的清单：编号和样子（施工 9-1 下）。包的配置项的名字、说明照它。
pub fn manifests(found: &[Found]) -> Vec<(String, Manifest)> {
    found
        .iter()
        .filter_map(|one| match &one.read {
            Ok(manifest) => Some((one.id.clone(), manifest.clone())),
            Err(_) => None,
        })
        .collect()
}

/// 这时读成了的清单从哪拿（施工 F-5 补）：装卸以后配置清单变了，重写生成的文件时照它找包的配置项的字。
pub type Manifests = Box<dyn Fn() -> Vec<(String, Manifest)> + Send>;

/// 写生成的三份：清单照 `items`，包的配置项的字照 `manifests`，字照 `ui.language` 的最终值 `values`，`auto` 的照系统的
/// 语言 `locale`。核心起来时写一次，之后照 [`follow()`]。写不成的一份记一条 `WARN`，不影响起不起得来。
pub fn generate(
    root: &DataRoot,
    resources: &ResourceRoot,
    locale: Option<&str>,
    values: &Values,
    items: &[Item],
    manifests: &[(String, Manifest)],
) {
    let ui = UiSettings::from(values);
    let language = ui.language_for(locale);
    let manifests = manifests
        .iter()
        .map(|(id, manifest)| (id.as_str(), manifest));
    let texts = match Human::load(resources, language) {
        Ok(words) => render(items, &words.with_packages(manifests, language))
            .map(|text| text.map_err(|error| error.to_string())),
        Err(error) => FILES.map(|_| Err(error.to_string())),
    };
    let dir = root.config_reference();
    for (name, text) in FILES.into_iter().zip(texts) {
        let written = text.and_then(|text| {
            generated::write_inside(&dir.join(name), text.as_bytes())
                .map_err(|error| error.to_string())
        });
        if let Err(error) = written {
            tracing::warn!(
                target: TARGET,
                // 运行日志里写相对数据根的位置，不写家目录（`log.md`）。
                file = %dir
                    .join(name)
                    .strip_prefix(root.path())
                    .unwrap_or(Path::new(name))
                    .to_string_lossy()
                    .replace('\\', "/"),
                error = %error,
                "config schema not written"
            );
        }
    }
}

mod follow;

pub use follow::follow;

#[cfg(test)]
mod tests;
