//! 造会话时可以换的几样（从 `mod.rs` 挪出来，那边放不下了）：权限、有没有人能确认、工作目录、沙盒（施工 4-3 下），场所、
//! 父会话、记忆的范围、预设、群会话这些线上的（施工 7-5 起）。

use super::*;

/// 造会话时可以换的几样（施工 4-3 下）。
pub struct Opening {
    /// 开始时的权限。
    pub permission: Permission,
    /// 有没有人能确认。
    pub attended: bool,
    /// 工作目录。
    pub cwd: String,
    /// 加进来的目录（施工 5-10 上）：和工作区一样能读能写。
    pub dirs: Vec<String>,
    /// 沙盒的助手：有的当这台机器上的沙盒能用（施工 5-4 上）。假工具不起它，随便一条路径就行；真的起命令的用
    /// [`miyu_sandbox::testkit::built_helper`]。
    pub sandbox: Option<PathBuf>,
}

/// 造会话时另外可以换的几样：派子代理用的三样（施工 7-5），一次性的（施工 7-9）。
pub struct Lines {
    /// 场所：默认在本机。
    pub venue: VenueId,
    /// 父会话和第几层：子会话才有。
    pub lineage: Option<Lineage>,
    /// 造子会话、给别的会话发命令的端口：没有的派不了子代理。
    pub sessions: Option<Arc<dyn SessionPort>>,
    /// 造会话的命令编号：默认 `cmd-0`；子会话向上回报时照它读回任务编号（`<父会话>/<编号>`，施工 7-6）。
    pub command: Option<CommandId>,
    /// 一次性的（`miyu ask` 开的那种）：没有头订阅着时回报只记下（施工 7-9）。默认不是。
    pub oneshot: bool,
    /// 用哪个模型（施工 8-8）：解析好的引用；默认没有，照这时的 `models.chat`。
    pub model: Option<String>,
    /// 记忆的范围（施工 R-3 下）：默认跟着人格。
    pub memory: MemoryScope,
    /// 预设（施工 P-2 上、中）：默认没有，全开。
    pub preset: Option<miyu_policy::preset::Chosen>,
    /// 核心交不交记忆（施工 R-2 下）：不交的是以前的版本造的会话，回合库里一条都没有。默认交。
    pub indexed: bool,
    /// 关不关起来（施工 5-12）：关起来的场所会话只碰得到自己的工作区。默认不关。
    pub confined: bool,
    /// 场所显示得了图片吗（施工 X-25）：默认显示得了。
    pub images: bool,
    /// 这个场所一段语音至多多长（施工 SD-1）。
    pub voice_max_ms: Option<u64>,
    /// 关掉沙盒（施工 SEC-10）：关起来的场所会话每一轮照会话的级别跑。默认不关。
    pub unsandboxed: bool,
    /// 群会话（施工 O-13 中）：默认不是。
    pub group: bool,
    /// 群会话的群聊近况最多几条（施工 O-13 再补）：默认不限。
    pub recent: Option<u64>,
    /// 「关于你」那两项（施工 P-9；R-6 再修照它判抽取写不写称呼）：默认都空，快照里没有那一块。
    pub profile: miyu_policy::Profile,
    /// 会话编号（施工 5-14：命令里要写会话的默认工作区）：默认照这一刻新编一个。
    pub id: Option<SessionId>,
    /// 装了的功能（施工 PN-3）：交了的照它认工具归哪个功能，预设的几层照数据根和资源目录找，和核心里一样；默认不交，工具照包认。
    pub features: Option<miyu_policy::features::Features>,
    /// 扩展的挂接点（施工 HK-1 起）：默认没有。
    pub hooks: Option<Arc<dyn miyu_tool::HooksPort>>,
}

impl Default for Lines {
    /// 本机的主会话，派不了子代理。
    fn default() -> Lines {
        Lines {
            venue: VenueId::parse("local").expect("场所合写法"),
            lineage: None,
            sessions: None,
            command: None,
            oneshot: false,
            model: None,
            memory: MemoryScope::Persona,
            preset: None,
            indexed: true,
            group: false,
            recent: None,
            confined: false,
            images: true,
            voice_max_ms: None,
            unsandboxed: false,
            profile: miyu_policy::Profile::default(),
            id: None,
            features: None,
            hooks: None,
        }
    }
}

impl Default for Opening {
    /// 工作区这一级，有人能确认，工作目录照 [`environment`]，沙盒用不了。
    fn default() -> Opening {
        Opening {
            permission: Permission {
                level: Level::Full,
                read_only: false,
            },
            attended: true,
            cwd: environment().cwd,
            dirs: Vec::new(),
            sandbox: None,
        }
    }
}
