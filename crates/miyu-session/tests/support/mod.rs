//! 几个测试共用的：临时的数据根、源码树里的资源目录、带时限的等待、等一轮说完。剧本端口在
//! `miyu_session::testkit`。

#![allow(dead_code, reason = "几个测试各用其中一部分")]

pub mod calling;
pub mod dreaming;
pub mod eval;
pub mod extracting;
pub mod jobs;
mod logs;
pub mod meaning;
mod opening;
pub mod package;
mod pushes;
pub mod remote_embedding;
pub mod resources;
pub mod routing;
mod scratch;
pub mod table;

#[allow(
    unused_imports,
    reason = "挪进 logs.rs 的几样：每个测试程序用到的不一样"
)]
pub use logs::{LogDir, kinds, until_logged, until_logged_within};
pub use opening::{Lines, Opening};
#[allow(
    unused_imports,
    reason = "挪进 pushes.rs 的两样：每个测试程序用到的不一样"
)]
pub use pushes::{until_delta, until_turn_ends};
pub use scratch::Scratch;
#[allow(unused_imports, reason = "只有沙盒那几个测试用")]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{Event, Level, Permission};
use miyu_kernel::facts::Environment;
use miyu_kernel::id::{CommandId, SessionId, VenueId};
use miyu_kernel::origin::{By, Person};
use miyu_kernel::session::{Command, Outcome};
use miyu_kernel::time::{Timestamp, UtcOffset};
use miyu_policy::memory::MemoryScope;
use miyu_session::{
    Configs, Create, Handle, Jobs, Lineage, Load, Models, SessionPort, Stopped, Subscription,
    create, load_placed, new_id,
};
use miyu_session::{Memory, Placed, SummaryTexts, Workplace};
use miyu_store::env::{Env, Platform};
use miyu_store::index::{FILE, SessionIndex};
use miyu_store::log::read_events;
use miyu_store::memory::MemoryLogs;
use miyu_store::recall::RecallIndexes;
use miyu_store::resources::ResourceRoot;
use miyu_store::root::DataRoot;
use miyu_store::usage::UsageIndex;
use miyu_tool::{Catalog, Log};

/// 一个临时的数据根，建好了骨架；源码树里的资源目录；一个假的系统家目录（施工 4-3 下）。
pub struct Home {
    pub scratch: Scratch,
    pub root: DataRoot,
    pub resources: ResourceRoot,
    pub home: PathBuf,
    /// 执行器的任务表（施工 7-3）：这个场地里的会话共用一张，和核心里一样。
    pub jobs: Arc<Jobs>,
    /// alice 的会话列表的索引（施工 3-8 七补）：这个场地里造的、载入的会话都往里写，和核心里一样。
    pub index: Arc<SessionIndex>,
    /// 用量汇总（施工 8-15）：这个场地里造的、载入的会话都往里写，和核心里一样。
    pub usage: Arc<UsageIndex>,
    /// 造的、载入的会话从这里取配置（施工 8-4）：默认是全空的一份，测试换成自己的。
    pub configs: Configs,
    /// 核心一份的记忆（施工 R-2 下照数据根造：第一次开回合库时记日志、补齐旧会话）。
    pub memory: Arc<Memory>,
    /// 回合库的登记（施工 R-2 上）：这个场地里造的、载入的主会话都往里写，和核心里一样。
    pub recall: Arc<RecallIndexes>,
    /// 记忆日志的登记（施工 R-3 中）：三件工具经它记、忘、搜。
    pub logs: Arc<MemoryLogs>,
    /// 核心一份的知识库（施工 K-1 下）：造的、载入的会话都照它查，和核心里一样。
    pub knowledge: Arc<miyu_store::knowledge::Knowledge>,
    /// 每个场所开着的场所插件（施工 O-60）：造的、载入的会话都照它，测试照它开关。
    pub plugins: miyu_session::VenuePlugins,
}

impl Home {
    pub fn new() -> Home {
        Home::in_scratch(Scratch::new())
    }

    /// 场地不在系统的临时目录里（施工 4-3 下）：数据根是 `data/`，假的家是 `home/`，另有工作区 `work/`、
    /// 边界以外的 `other/`，都在 [`Scratch::outside_temp`] 里。
    pub fn outside_temp() -> Home {
        let home = Home::in_scratch(Scratch::outside_temp());
        for dir in ["work", "other"] {
            std::fs::create_dir_all(home.scratch.0.join(dir)).expect("建得了目录");
        }
        home
    }

    fn in_scratch(scratch: Scratch) -> Home {
        std::fs::create_dir_all(&scratch.0).expect("建得了临时目录");
        let env = Env {
            platform: Platform::current(),
            miyu_home: Some(scratch.0.join("data").into_os_string()),
            home: None,
            xdg_cache_home: None,
            local_app_data: None,
            miyu_resources: None,
            exe: None,
        };
        let root = DataRoot::locate(&env).expect("MIYU_HOME 是绝对路径");
        root.prepare().expect("临时目录里建得了骨架");
        // 出厂不带人格（施工 P-4 下）：样本的软件工程师装进数据根，测试照旧用 `engineer`。
        miyu_session::testkit::install_sample_persona(&root);
        let home = scratch.0.join("home");
        std::fs::create_dir_all(&home).expect("建得了假的家");
        let (index, _) = SessionIndex::open(&root.index().join(FILE));
        let (usage, _) = UsageIndex::open(&root);
        let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
        let memory = Memory::new(
            &root,
            Some(SummaryTexts::load(&resources).expect("读得到摘要的字")),
        );
        Home {
            knowledge: Arc::new(
                miyu_store::knowledge::Knowledge::new(&root).with_extractor(extractor()),
            ),
            recall: Arc::clone(&memory.turns),
            logs: Arc::clone(&memory.logs),
            memory,
            usage: Arc::new(usage),
            scratch,
            root,
            home,
            jobs: Arc::new(Jobs::new()),
            index: Arc::new(index),
            configs: miyu_session::fixed(Default::default()),
            plugins: miyu_session::VenuePlugins::default(),
            resources: ResourceRoot::at(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources"),
            ),
        }
    }

    /// 造一个软件工程师的会话，请求模型的端口由 `models` 造，没有工具。造会话的命令编号是 `cmd-0`。
    pub async fn create(&self, models: &dyn Models) -> Handle {
        self.create_with(models, &Catalog::default()).await
    }

    /// 造一个软件工程师的会话，工具面照目录 `tools`（施工 4-1）。
    pub async fn create_with(&self, models: &dyn Models, tools: &Catalog) -> Handle {
        self.create_as(models, tools, Opening::default()).await
    }

    /// 造一个软件工程师的会话，权限、有没有人能确认、工作目录照 `opening`（施工 4-3 下）。
    pub async fn create_as(
        &self,
        models: &dyn Models,
        tools: &Catalog,
        opening: Opening,
    ) -> Handle {
        self.create_full(models, tools, opening, Lines::default())
            .await
    }

    /// 同 [`Home::create_as`]，场所、父会话、造子会话的端口照 `lines`（施工 7-5）。
    pub async fn create_full(
        &self,
        models: &dyn Models,
        tools: &Catalog,
        opening: Opening,
        lines: Lines,
    ) -> Handle {
        let tools = &miyu_tool::Shelf::new(tools.clone());
        let created = create(Create {
            root: &self.root,
            resources: &self.resources,
            id: lines.id.clone().unwrap_or_else(|| new_id(now())),
            persona: Some("engineer"),
            persona_texts: miyu_session::testkit::sample_persona_texts(),
            profile: lines.profile,
            personas: miyu_store::personas::Personas::new(&self.resources, &self.root),
            memory_scope: lines.memory,
            venue: lines.venue,
            permission: opening.permission,
            attended: opening.attended,
            oneshot: lines.oneshot,
            environment: Environment {
                cwd: opening.cwd,
                dirs: opening.dirs,
                ..environment()
            },
            command: lines.command.unwrap_or_else(|| id("cmd-0")),
            by: alice(),
            models,
            tools: tools.clone(),
            home: Some(&self.home),
            sandbox: opening.sandbox.as_deref(),
            lineage: lines.lineage,
            sessions: lines.sessions,
            packages: None,
            schedules: None,
            hooks: lines.hooks.clone(),
            jobs: &self.jobs,
            index: Some(Arc::clone(&self.index)),
            usage: Some(Arc::clone(&self.usage)),
            configs: self.configs.clone(),
            reread: None,
            model: lines.model,
            knowledge: Some(Arc::clone(&self.knowledge)),
            vectors: self.memory.vectors().cloned(),
            installed: Some(Arc::new(|| Arc::new(Vec::new()))),
            plugins: self.plugins.clone(),
            memory: lines.indexed.then(|| self.memory()),
            preset: lines.preset,
            no_tools: false,
            presets: lines.features.map(|features| miyu_session::PresetPlaces {
                presets: miyu_store::presets::Presets::new(&self.resources, &self.root),
                features,
                offers: None,
                overrides: None,
                edits: None,
                off: None,
            }),
            group: lines.group.then_some(miyu_session::GroupSettings {
                recent: lines.recent,
            }),
            confined: lines.confined,
            images: lines.images,
            titles: true,
            dream: None,
            origin: None,
            voice_max_ms: lines.voice_max_ms,
            unsandboxed: lines.unsandboxed,
        });
        within("造会话", created).await.expect("造得出会话")
    }

    /// 载入会话 `session`，请求模型的端口由 `models` 造，工具目录是空的。
    pub async fn load(&self, session: &SessionId, models: &dyn Models) -> Handle {
        self.load_with(session, models, &Catalog::default()).await
    }

    /// 载入会话 `session`，执行工具照目录 `tools`（施工 4-2）。
    pub async fn load_with(
        &self,
        session: &SessionId,
        models: &dyn Models,
        tools: &Catalog,
    ) -> Handle {
        self.load_at(session, models, tools, &environment().cwd)
            .await
    }

    /// 同 [`Home::load_with`]，工作目录是 `cwd`（施工 4-6 上：载入以后照样在那个工作区里干活）。
    pub async fn load_at(
        &self,
        session: &SessionId,
        models: &dyn Models,
        tools: &Catalog,
        cwd: &str,
    ) -> Handle {
        self.load_full(session, models, tools, cwd, None).await
    }

    /// 同 [`Home::load_at`]，造子会话的端口是 `sessions`（施工 7-5）。
    pub async fn load_full(
        &self,
        session: &SessionId,
        models: &dyn Models,
        tools: &Catalog,
        cwd: &str,
        sessions: Option<Arc<dyn SessionPort>>,
    ) -> Handle {
        let environment = Environment {
            cwd: cwd.to_string(),
            ..environment()
        };
        self.load_in(session, models, tools, environment, sessions)
            .await
    }

    /// 同 [`Home::load_full`]，这台机器的环境（时区、工作目录）照 `environment`（施工 O-13 中：换了时区的机器上载入）。
    pub async fn load_in(
        &self,
        session: &SessionId,
        models: &dyn Models,
        tools: &Catalog,
        environment: Environment,
        sessions: Option<Arc<dyn SessionPort>>,
    ) -> Handle {
        self.load_placed(
            session,
            models,
            tools,
            Workplace::Given(environment),
            sessions,
        )
        .await
    }

    /// 同 [`Home::load_in`]，在哪干活照 `place`（施工 V-2 三补：照日志里最后一次记下的挑）。
    pub async fn load_placed(
        &self,
        session: &SessionId,
        models: &dyn Models,
        tools: &Catalog,
        place: Workplace<'_>,
        sessions: Option<Arc<dyn SessionPort>>,
    ) -> Handle {
        self.placing(session, models, tools, place, sessions)
            .await
            .0
    }

    /// 同 [`Home::load_with`]，刚分叉出来的支线，交过去分叉读好的底子 `forked`（施工 V-39 下）。
    pub async fn load_forked_with(
        &self,
        session: &SessionId,
        forked: miyu_session::ForkedBase,
        models: &dyn Models,
        tools: &Catalog,
    ) -> Handle {
        self.placing_forked(
            session,
            models,
            tools,
            Workplace::Given(environment()),
            None,
            Some(forked),
        )
        .await
        .0
    }

    /// 同 [`Home::load_placed`]，另交回载入交回的那几样（施工 V-37 上：要不要认派到一半的空子会话）。
    pub async fn placing(
        &self,
        session: &SessionId,
        models: &dyn Models,
        tools: &Catalog,
        place: Workplace<'_>,
        sessions: Option<Arc<dyn SessionPort>>,
    ) -> (Handle, Placed) {
        self.placing_forked(session, models, tools, place, sessions, None)
            .await
    }

    /// 同 [`Home::placing`]，交过去分叉读好的底子 `forked`（施工 V-39 下）。
    pub async fn placing_forked(
        &self,
        session: &SessionId,
        models: &dyn Models,
        tools: &Catalog,
        place: Workplace<'_>,
        sessions: Option<Arc<dyn SessionPort>>,
        forked: Option<miyu_session::ForkedBase>,
    ) -> (Handle, Placed) {
        let tools = &miyu_tool::Shelf::new(tools.clone());
        let loaded = load_placed(Load {
            root: &self.root,
            personas: miyu_store::personas::Personas::new(&self.resources, &self.root),
            resources: &self.resources,
            id: session.clone(),
            place,
            models,
            tools: tools.clone(),
            home: Some(&self.home),
            // 载入以后的测试不执行命令：沙盒用不了。
            sandbox: None,
            sessions,
            packages: None,
            schedules: None,
            hooks: None,
            jobs: &self.jobs,
            index: Some(Arc::clone(&self.index)),
            usage: Some(Arc::clone(&self.usage)),
            configs: self.configs.clone(),
            reread: None,
            knowledge: Some(Arc::clone(&self.knowledge)),
            vectors: self.memory.vectors().cloned(),
            installed: Some(Arc::new(|| Arc::new(Vec::new()))),
            plugins: self.plugins.clone(),
            memory: Some(self.memory()),
            presets: None,
            forked,
        });
        within("载入", loaded).await.expect("载入得了会话")
    }

    /// 交给造的、载入的会话的记忆：这个场地的回合库登记和记忆日志登记（施工 R-3 中）。
    pub fn memory(&self) -> Arc<Memory> {
        Arc::clone(&self.memory)
    }

    /// 磁盘上会话 `session` 的日志，照先后。
    pub fn log(&self, session: &SessionId) -> Vec<Event> {
        let dir = self.root.session_dir(session);
        read_events(&dir).expect("日志读得出")
    }

    /// 会话 `session` 日志的只读入口，照它磁盘上真实的目录（施工 C-4：`history` 读别的会话时会话表交出的）。
    pub fn read_log(&self, session: &SessionId) -> Log {
        Log::new(LogDir(self.root.session_dir(session)))
    }
}

/// 测试里最多等多久：出了毛病时说清卡在哪，不一直等下去。原来十秒，几个会话同时编译、跑测试时机器忙，造一个会话都会
/// 超过十秒（2026-10-07 通讯平台的会话报的 guard 测试红 13 个、单独重跑全过），放到六十秒：只在出错时等满，不让测试变慢。
const WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// 等 `what` 最多 [`WAIT`]。
pub async fn within<T>(what: &str, future: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(WAIT, future)
        .await
        .unwrap_or_else(|_| panic!("六十秒内没等到{what}"))
}

/// 发命令 `command`，编号 `id`，等回应。关起来的会话里照群里的一个人（[`stranger`]）说：那里只有平台桥代表外部的人说话，
/// 本人的话进不去；本人说的那一轮照会话的级别跑，不关着（施工 SEC-9）。
pub async fn ask(handle: &Handle, id_text: &str, command: Command) -> Result<Outcome, Stopped> {
    let by = match handle.confined() {
        true => stranger(),
        false => alice(),
    };
    within(
        &format!("命令 {id_text} 的回应"),
        handle.command(id(id_text), by, command),
    )
    .await
}

/// 订阅。
pub async fn watch(handle: &Handle) -> Subscription {
    within("订阅", handle.subscribe())
        .await
        .expect("会话在跑，订阅得上")
}

/// 有计划地停下，等它停好。
pub async fn stop(handle: &Handle) {
    within("停下", handle.stop())
        .await
        .expect("会话在跑，停得下");
}

/// 现在，照系统时间。
pub fn now() -> Timestamp {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("1970 年以后")
        .as_millis();
    Timestamp::from_unix_millis(i64::try_from(millis).expect("在范围里")).expect("在范围里")
}

pub fn alice() -> By {
    By::Person(Person::default())
}

/// 群里的一个人：alice 听不到只给他的（记忆的听众，`memory.md` 第九条）。
pub fn stranger() -> By {
    By::External(miyu_kernel::origin::External {
        venue: VenueId::parse("qq:group:1").expect("合写法"),
        id: miyu_kernel::id::ExternalId::parse("qq:10001").expect("合写法"),
        owner: false,
        role: None,
        trusted: false,
    })
}

pub fn environment() -> Environment {
    Environment {
        offset: UtcOffset::from_minutes(540).expect("东九区在范围里"),
        cwd: "~/src/miyu".to_string(),
        dirs: Vec::new(),
    }
}

pub fn id(text: &str) -> CommandId {
    CommandId::parse(text).expect("命令编号合写法")
}

/// 说一句。
pub fn say(words: &str) -> Command {
    Command::Send {
        blocks: vec![Block::Text(Text::new(words.to_string()))],
        urgent: false,
        venue: None,
    }
}

/// cargo 编出来的抽字的小程序 `miyu-extract`（施工 K-5）：和测试程序所在的 `deps/` 同一层；没编的没有（要它的测试自己查）。
pub fn extractor() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.parent()?;
    let program = dir.join(format!("miyu-extract{}", std::env::consts::EXE_SUFFIX));
    program.is_file().then_some(program)
}
