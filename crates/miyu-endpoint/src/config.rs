//! 配置服务（`internal/blueprint/config.md`「怎么走」第二、三、五、六条，施工 8-2、8-3）：核心起来时读配置
//! 和信任的记录，合出不算项目配置的最终值；造会话、说话、`config.get` 时照目录找项目配置，带上信任着的那一份
//! 再合一次。
//!
//! - [`Config::load`]：起来时读一次。读不进来不影响起不起得来（G8）：问题记下，那一层照空的算，每份有问题的文件记一条
//!   `WARN config problems`。
//! - [`Config::resolved`]：不算项目配置的最终值；`Config::with_project`：照一个目录带上项目配置。
//! - 协议上的 `config.schema`、`config.get`、`config.check` 在 `config/methods.rs`，`config.set` 在 `config/set.rs`，
//!   `config.trust` 在 `config/trusting.rs`（施工 8-3），写成 JSON 的几样在 `config/wire.rs`，留痕在 `config/journal.rs`。
//!   配置清单装不下的表照代码改整份字（`mcp.set`、`mcp.remove`，施工 X-26）在 `config/rewrite.rs`。
//!
//! 只有核心写配置文件（G4），核心里只有这一个配置服务：它住在一把锁里，改、查排着队一件件办。改之前先把文件重读一遍，
//! 手改过的照新的字改（G5 第 4 条）；写成了换上新的最终值，新的连接、新的会话照它。
//!
//! 施工 8-4：监视几份文件，手改了当场重读（`config/observe.rs`）；每换上一份新的，交给会话、核心，配置变了
//! 推 `config.changed`（`config/hub.rs`、`config/push.rs`）。
//!
//! 施工 8-5：密钥文件也在这里（`crate::secrets`）：起来时读、手改了重读，引用的密钥、环境变量取不到的报警告
//! （`Config::missing`），密钥文件的错误算进 `config_errors`。
//!
//! 施工 8-18：模型默认的思考强度不在档位里的也在 `Config::missing` 里报（`config/effort.rs`）：档位要核心一份的模型资料，
//! 核心起来时交进来（`Core::with_model_data`）。

pub(crate) mod checking;
mod choices;
mod dirs;
mod effort;
pub(crate) mod enabled;
mod environment;
pub(crate) mod file;
pub(crate) mod forget;
pub(crate) mod from_package;
pub(crate) mod handout;
pub(crate) mod hub;
mod inherited;
pub(crate) mod journal;
pub(crate) mod left;
pub(crate) mod methods;
pub(crate) mod observe;
mod options;
pub(crate) mod project;
pub(crate) mod provided;
pub(crate) mod push;
pub(crate) mod refit;
pub(crate) mod rewrite;
mod schema_item;
mod sections;
pub(crate) mod set;
mod shared;
mod trust;
pub(crate) mod trusting;
mod unused;
pub(crate) mod wire;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use miyu_config::merge::{Layers, Packaged, Resolved, Trust, merge};
use miyu_config::{Item, Layer};
use miyu_session::ModelData;
use miyu_store::root::DataRoot;

pub use environment::Environment;
use file::File;
pub use left::Left;

use crate::secrets::SecretsFile;

/// 运行日志的目标（`config.md`「出错」）。
pub(crate) const TARGET: &str = "miyu::config";

/// 系统配置给人看的写法：相对数据根（[`DataRoot::config_file`]，设计 55 的 `etc/`）。
const SYSTEM: &str = "etc/config.toml";

/// 密钥文件给人看的写法（施工 8-5）：相对数据根（[`DataRoot::secrets_file`]，设计 55 的 `etc/private/`）。
const SECRETS: &str = "etc/private/secrets.toml";

/// 核心新建系统配置时第一行指向的 Schema，相对这份文件所在的 `etc/`（第五条第 2 条第 6 款）：生成的参考文件在
/// [`DataRoot::config_reference`]。
const SYSTEM_SCHEMA: &str = "../var/cache/config/config.schema.json";

/// 手里的配置。
#[derive(Debug, Clone)]
pub struct Config {
    /// 登记的全部配置项。
    items: Vec<Item>,
    /// 已经卸掉的包留下的设置项的前缀（施工 PK-5补，`config/left.rs`）：读的时候这几个键不报不认识。
    left: Left,
    /// 系统的家目录（真实的位置）：项目配置往上找到它就停，写成 `~/…`。
    home: Option<PathBuf>,
    /// 数据根（真实的位置）：落在它里面的目录不找项目配置。
    data_root: PathBuf,
    /// 起来时的环境变量：只有带 `env` 的项的，名字到值。
    env: BTreeMap<&'static str, String>,
    /// 核心的环境：`{ env = … }` 照它取（施工 8-5）。
    environment: Environment,
    /// 配置（施工 SU-3 上起只有这一层能改）。
    pub(crate) system: File,
    /// 信任的记录。
    trust: Vec<trust::Record>,
    /// 密钥文件（施工 8-5）：`secrets.toml`，只有这一份（施工 SU-3 上）。
    pub(crate) secrets: SecretsFile,
    /// 几份核心自己写的文件在哪（施工 8-3）。
    pub(crate) places: Places,
    /// 不算项目配置的最终值。
    resolved: Resolved,
    /// 核心一份的模型资料（施工 8-18）：查模型默认的思考强度在不在档位里。没交的（单独读配置的测试）不查。
    models: Option<Arc<ModelData>>,
    /// 装着、开着的包带的供应商（施工 PV-4，`config/provided.rs`），照包的先后。
    declared: Vec<provided::Declared>,
    /// 包这一层：照 `declared`、系统配置算好的（[`Config::repack`]）。
    packaged: Packaged,
    /// 包带的供应商没出现、没全收的（`miyu check` 提示）。
    clashes: Vec<provided::Clash>,
}

/// 系统的语言 `locale`（`LANG` 这些）说的是哪种界面语言：`zh`、`ja` 开头的照它，别的、没有的是 `en`（同
/// `UiSettings::language_for`）。
fn language_of(locale: Option<&str>) -> String {
    match locale {
        Some(locale) if locale.starts_with("zh") => "zh",
        Some(locale) if locale.starts_with("ja") => "ja",
        _ => "en",
    }
    .to_string()
}

/// 系统配置在哪、给人看的写法（相对数据根）。
fn system_at(root: &DataRoot) -> (PathBuf, String) {
    (root.config_file(), SYSTEM.to_string())
}

/// 密钥文件在哪：`etc/private/secrets.toml`。
fn secrets_path(root: &DataRoot) -> PathBuf {
    root.secrets_file()
}

/// 核心自己写的几份文件在哪：信任的记录、日志（施工 8-3；施工 SU-5 上起只有一份）。
#[derive(Debug, Clone)]
pub(crate) struct Places {
    /// `trust.toml`。
    trust: PathBuf,
    /// 日志 `journal.jsonl`。
    pub(crate) journal: PathBuf,
}

impl Places {
    fn of(root: &DataRoot) -> Places {
        Places {
            trust: root.trust_file(),
            journal: root.journal_file(),
        }
    }

    /// 给人看的写法：相对数据根。
    fn shown(&self, file: &str) -> String {
        file.to_string()
    }
}

/// 一个目录找到的项目配置。
#[derive(Debug, Clone)]
pub(crate) struct Project {
    /// 仓库在哪：`.miyu` 所在的那一层，真实的位置（施工 8-3：信任记的是它）。
    pub(crate) repo: PathBuf,
    /// 读好的那一份。
    pub(crate) file: File,
    /// 信不信任。
    pub(crate) trust: Trust,
}

impl Project {
    /// 还没问过信不信任的（没有记录、内容变了）：它在哪。信任着的、选了不信任的是空的。
    pub(crate) fn untrusted(self) -> Option<String> {
        (self.trust == Trust::Unknown).then_some(self.file.shown)
    }
}

impl Config {
    /// 起来时读：数据根 `root` 里的配置、信任的记录和密钥文件（施工 8-5），照清单 `items`
    /// 认，带 `env` 的项照 `environment` 读环境变量（只读这一次），`{ env = … }` 也照它。`home` 是系统的家目录。
    pub fn load(
        root: &DataRoot,
        home: Option<&Path>,
        items: Vec<Item>,
        environment: Environment,
    ) -> Config {
        Config::load_leaving(root, home, (items, Left::default()), environment)
    }

    /// 同 [`Config::load`]，另带已经卸掉的包留下的设置项的前缀 `left`（施工 PK-5补）：这几个键不报不认识。核心起来时用它。
    pub fn load_leaving(
        root: &DataRoot,
        home: Option<&Path>,
        (items, left): (Vec<Item>, Left),
        environment: Environment,
    ) -> Config {
        let env: BTreeMap<&'static str, String> = items
            .iter()
            .filter_map(|item| item.env)
            .filter_map(|name| environment.get(name).map(|value| (name, value)))
            .collect();
        let (path, shown) = system_at(root);
        let system = File::read((&items, &left), Layer::System, path, shown);
        let trust_path = root.trust_file();
        let trust = trust::read(&trust_path).unwrap_or_else(|error| {
            tracing::warn!(
                target: TARGET,
                file = %trust::FILE,
                error = %error,
                "trust not read"
            );
            Vec::new()
        });
        let (errors, warnings) = system.counts();
        if errors + warnings > 0 {
            tracing::warn!(target: TARGET, file = %system.shown, errors, warnings, "config problems");
        }
        let secrets = SecretsFile::read(&secrets_path(root), SECRETS);
        crate::secrets::told(&secrets);
        let mut config = Config::assemble(root, home, items, env, system, trust);
        config.left = left;
        config.environment = environment;
        config.secrets = secrets;
        config
    }

    /// 什么都没读：全是默认值（核心不给配置的时候，例如协议端点的测试）。
    pub fn defaults(root: &DataRoot, items: Vec<Item>) -> Config {
        let (path, shown) = system_at(root);
        let system = File::nothing(Layer::System, &path, &shown);
        Config::assemble(root, None, items, BTreeMap::new(), system, Vec::new())
    }

    /// 起来时读的、默认的两条路共用。
    fn assemble(
        root: &DataRoot,
        home: Option<&Path>,
        items: Vec<Item>,
        env: BTreeMap<&'static str, String>,
        system: File,
        trust: Vec<trust::Record>,
    ) -> Config {
        let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let mut config = Config {
            home: home.map(real),
            data_root: real(root.path()),
            items,
            left: Left::default(),
            env,
            system,
            trust,
            environment: Environment::of(&[]),
            secrets: SecretsFile::nothing(&secrets_path(root), SECRETS),
            places: Places::of(root),
            resolved: Resolved::default(),
            models: None,
            declared: Vec::new(),
            packaged: Packaged::default(),
            clashes: Vec::new(),
        };
        config.resolved = config.merged(None);
        config
    }

    /// 换上装着、开着的包带的供应商 `declared`（施工 PV-4）：包这一层、最终值跟着重算。和手里的一样的什么都不做，交回 `false`。
    pub(crate) fn provide(&mut self, declared: Vec<provided::Declared>) -> bool {
        if self.declared == declared {
            return false;
        }
        self.declared = declared;
        self.repack();
        self.resolved = self.merged(None);
        true
    }

    /// 包带的供应商没出现、没全收的（施工 PV-4）。
    pub(crate) fn clashes(&self) -> &[provided::Clash] {
        &self.clashes
    }

    /// 照 `declared`、这时的系统配置和清单重算包这一层（施工 PV-4）：名字照系统配置里定了的界面语言挑，没定、`auto` 的照核心的
    /// 环境的语言（同 `UiSettings::language_for`）。
    fn repack(&mut self) {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| self.environment.get(name));
        let language = match self.system.parsed.entries.get("ui.language") {
            Some(entry) => match &entry.value {
                miyu_config::Value::Text(language) if language != "auto" => language.to_string(),
                _ => language_of(locale.as_deref()),
            },
            None => language_of(locale.as_deref()),
        };
        (self.packaged, self.clashes) =
            provided::layer(&self.items, &self.declared, &self.system.parsed, &language);
    }

    /// 登记的全部配置项。
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// 读一份配置文件要的两样（施工 PK-5补）：登记的全部配置项、已经卸掉的包留下的设置项的前缀。
    pub(crate) fn reading(&self) -> (&[Item], &Left) {
        (&self.items, &self.left)
    }

    /// 已经卸掉的包留下的设置项的前缀（施工 PK-5补）。
    pub(crate) fn left(&self) -> &Left {
        &self.left
    }

    /// 模型默认的思考强度照 `data` 查档位（施工 8-18）：核心造家底时交进来。
    pub(crate) fn set_models(&mut self, data: Arc<ModelData>) {
        self.models = Some(data);
    }

    /// 不算项目配置的最终值。
    pub fn resolved(&self) -> &Resolved {
        &self.resolved
    }

    /// 系统配置、密钥文件（施工 8-5）里现在有几处错误（不算警告）：握手的 `config_errors`。引用的供应商、池没有的
    /// （施工 8-8，`Config::missing` 里的 `bad_reference`）也算。
    pub fn errors(&self) -> usize {
        let dangling = self
            .missing(&self.system.parsed, self.system.layer)
            .into_iter()
            .filter(|problem| problem.severity() == miyu_config::problem::Severity::Error)
            .count();
        self.system.counts().0 + self.secrets.errors() + dangling
    }

    /// 一份配置文件读进来以后另查的：引用的密钥、环境变量取不到的（施工 8-5，`unknown_secret`、`env_not_set`，警告；供应商另配的头的模板里引用的也算，施工 PH-1 补）；引用、
    /// 池的成员指的供应商、池在不算项目配置的最终值里没有的（施工 8-8，`bad_reference`，错误，只报不丢：路由当场照样说
    /// `no_model` 和为什么）；模型默认的思考强度不在档位里的（施工 8-18，`unknown_effort`，错误，只报不丢：请求照没写发）；
    /// 模型默认的温度这个模型用不了的（施工 8-22，`unusable_temperature`，同上）。
    pub(crate) fn missing(
        &self,
        parsed: &miyu_config::parse::Parsed,
        layer: Layer,
    ) -> Vec<miyu_config::problem::Problem> {
        self.missing_in(parsed, layer, &self.resolved)
    }

    /// 同 [`Config::missing`]，引用照「`parsed` 换掉它那一层」合出来的最终值查（施工 8-8）：`config.check` 查一段还没生效的
    /// 字，字里新配的供应商、池要算上。
    pub(crate) fn missing_if(
        &self,
        parsed: &miyu_config::parse::Parsed,
        layer: Layer,
    ) -> Vec<miyu_config::problem::Problem> {
        let mut layers = self.layers(None);
        match layer {
            Layer::System => layers.system = Some(parsed),
            Layer::Project => layers.project = Some((parsed, Trust::Trusted)),
        }
        let merged = merge(&self.items, &layers, &|name| self.env.get(name).cloned());
        self.missing_in(parsed, layer, &merged)
    }

    /// 照最终值 `resolved` 查 `parsed` 里引用的东西在不在、写的思考强度在不在档位里、写的温度这个模型用不用得了。
    fn missing_in(
        &self,
        parsed: &miyu_config::parse::Parsed,
        layer: Layer,
        resolved: &Resolved,
    ) -> Vec<miyu_config::problem::Problem> {
        let values = &resolved.values();
        let mut found = miyu_config::secret::missing(
            &self.items,
            parsed,
            layer,
            &|name| self.secrets.has(name),
            &|name| self.environment.has(name),
        );
        // 头模板里引用的（施工 PH-1 补）：和 key 一样报。
        found.extend(miyu_models::header_refs::missing(
            parsed,
            layer,
            &|name| self.secrets.has(name),
            &|name| self.environment.has(name),
        ));
        let (providers, pools) = (
            miyu_models::provider::configured(values),
            miyu_models::pools::names(values),
        );
        found.extend(miyu_config::dangling::dangling(
            &self.items,
            parsed,
            layer,
            &|name| providers.iter().any(|id| id == name),
            &|name| pools.iter().any(|pool| pool == name),
        ));
        // 别的软件源（施工 U23 下下）：叫 `official` 的、写了一半的、公钥读不成的。
        found.extend(crate::packages::source::feeds::problems(parsed, layer));
        if let Some(data) = &self.models {
            found.extend(effort::unknown(data, parsed, layer, resolved));
            found.extend(effort::unusable_temperature(data, parsed, layer, resolved));
        }
        found
    }

    /// 核心的环境里变量 `name` 设了、去掉前后空白不是空的（施工 8-11，`provider.detect`）：只说有没有，值不交出去。
    pub(crate) fn env_set(&self, name: &str) -> bool {
        self.environment.has(name)
    }

    /// 照引用取一个密钥（施工 8-6，路由取 key）：`{ secret }` 照密钥文件，`{ env }` 照核心的环境。没设的、设成空的、
    /// 有控制字符、太长的是空的。
    pub fn secret(
        &self,
        reference: &miyu_config::secret::Reference,
    ) -> Option<miyu_config::secret::Secret> {
        match reference {
            miyu_config::secret::Reference::Secret(name) => {
                self.secrets.stored.entries.get(name).cloned()
            }
            miyu_config::secret::Reference::Env(name) => self
                .environment
                .get(name)
                .and_then(|value| miyu_config::secret::Secret::new(&value).ok()),
        }
    }

    /// 带上目录 `dir`（头报的写法，`~` 照家目录换）的项目配置合出来的最终值；项目配置没有、没信任的，和
    /// [`Config::resolved`] 一样。交回找到的项目配置。
    pub(crate) fn with_project(&self, dir: &str) -> (Resolved, Option<Project>) {
        let project = self.project(dir);
        (self.merged(project.as_ref()), project)
    }

    /// 目录 `dir` 的项目配置：换成真实的位置往上找（第三条第 1 条），读、认信不信任。换不成、找不到的是空的。
    pub(crate) fn project(&self, dir: &str) -> Option<Project> {
        let start = miyu_fs::resolve(Path::new("/"), self.home.as_deref(), dir).ok()?;
        let repo = project::find(&start, self.home.as_deref(), &self.data_root)?;
        let path = project::config_in(&repo);
        let shown = project::shown(&path, self.home.as_deref());
        let file = File::read(self.reading(), Layer::Project, path, shown);
        let trust = match &file.version {
            Some(version) => trust::trust_of(&self.trust, &repo, version, self.home.as_deref()),
            None => Trust::Unknown,
        };
        Some(Project { repo, file, trust })
    }

    /// 目录 `dir` 的项目配置还没问过信不信任的：它在哪（`session.create`、`session.send` 回应的 `untrusted_project`）。
    pub(crate) fn untrusted(&self, dir: &str) -> Option<String> {
        self.project(dir).and_then(|project| project.untrusted())
    }

    /// 合一次：默认值、系统配置，再加上 `project`（有的话），最后是环境变量。
    fn merged(&self, project: Option<&Project>) -> Resolved {
        merge(&self.items, &self.layers(project), &|name| {
            self.env.get(name).cloned()
        })
    }

    /// 能改的那一份文件：系统配置（项目配置核心不写）。
    pub(crate) fn file(&self) -> &File {
        &self.system
    }

    /// 换上一份新的系统配置（写成了、重读了），最终值跟着重算。
    pub(crate) fn replace(&mut self, file: File) {
        self.system = file;
        self.repack();
        self.resolved = self.merged(None);
    }

    /// 新建系统配置时第一行指向的 Schema。
    pub(crate) fn schema() -> &'static str {
        SYSTEM_SCHEMA
    }

    /// 要合的几层。
    pub(crate) fn layers<'a>(&'a self, project: Option<&'a Project>) -> Layers<'a> {
        Layers {
            package: Some(&self.packaged),
            system: Some(&self.system.parsed),
            project: project.map(|project| (&project.file.parsed, project.trust)),
        }
    }
}

/// 读这一刻的系统自动压缩开关（施工 AC-1）：斜杠命令查状态、换人格或预设时用。
pub(crate) fn auto_compaction(core: &crate::Core) -> bool {
    core.reread_config();
    let values = core.config().resolved().values();
    miyu_session::settings::CompactionSettings::from(&values).auto
}
