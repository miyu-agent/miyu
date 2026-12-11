//! 扩展能力（施工 9-4 下上，`internal/designs/05-内核接口.md` 第三节）：清单的 `[process] capabilities` 声明要哪些，主人
//! 在开的那一下批（`extensions.md`）。只认这张表里的二十四个名字（施工 X-15 上加了 `widgets`，施工 X-20 加了 `context.system`，施工 X-18 加了 `packages.call`，施工 N-5 加了 `search`，施工 X-30 加了 `memory.write`，施工 XG-1 下加了 `tools.commands`，施工 LP-1 加了 `login.page`，施工 MD-1 加了 `model.driver`，施工 VC-1 加了 `audio.record`、`audio.play`，施工 PK-1 加了 `provider.key`，施工 VL-1 加了 `notify`），先后照这张表。
//! 出厂的包算批过声明的全部，[`Capability::needs_person`] 的几项除外（施工 LP-1：`login.page` 出厂的也要人批；施工 PK-1：
//! `provider.key` 也是）。

/// 一种扩展能力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    /// 向工具目录提供工具。
    Tools,
    /// 提供的工具会跑命令（施工 XG-1 下，设计 `63-扩展工具的效果和声明.md` 第七节第 3 条）：规格写了 `runs_commands` 的要它，命令里
    /// 能以这个会话的身份调她的工具（`miyu call`）。
    ToolsCommands,
    /// 提供斜杠命令。
    Commands,
    /// 在界面上显示它自己的内容（施工 X-15 上，设计 `33-界面扩展.md`）。
    Widgets,
    /// 回合开始时往上下文注入内容。
    ContextInject,
    /// 往系统提示词尾部放一段（施工 X-20，`system.append`）。
    ContextSystem,
    /// 工具执行前放行、拒绝，或要求询问人。
    ToolGuard,
    /// 工具执行后改写结果。
    ToolRewrite,
    /// 读取会话的原始事件。
    EventsRead,
    /// 追加自己命名空间下的事件。
    EventsWrite,
    /// 用命令驱动会话。
    SessionsDrive,
    /// 调用其他软件包提供的方法（施工 X-18）：经总线照名字调（`bus.call`，对方清单 `[export]` 里的）；照包编号（`package.call`）
    /// 只调得到自己（施工 BUS-5）。
    PackagesCall,
    /// 当搜索来源（施工 N-5，清单 `[[search]]`）：人选了它，搜索词会交给它。
    Search,
    /// 提供模型驱动（施工 MD-1，清单 `[[driver]]`，设计 66 第十节）：用它的模型时，发给模型的全部对话都经过它。不附带网络。
    ModelDriver,
    /// 拿到模型那边配的某一家供应商的 key（施工 PK-1，清单 `[provider_key]`）：核心交给它的配置里多一格 `provider_key`，是
    /// 那一家的 key 的真值。出厂的也要人批。
    ProviderKey,
    /// 代表平台上的外部用户发命令：只给通讯平台的桥。
    ActForExternal,
    /// 替本机打开的页面换登录票（施工 LP-1，`login.ticket {via: "page"}`）：换到的票能换主人的设备令牌，出厂的也要人批。
    LoginPage,
    /// 访问网络。
    Network,
    /// 读指定的路径。
    FsRead,
    /// 写指定的路径。
    FsWrite,
    /// 录本机麦克风的声音（施工 VC-1，设计 `20-语音.md` 第十节）：语音识别、语音助手要。
    AudioRecord,
    /// 从本机的音箱、耳机放声音（施工 VC-1，设计 `20-语音.md` 第十节）：朗读、语音助手要。
    AudioPlay,
    /// 写记忆、知识库：记住、改、忘、恢复记忆，往知识库加、改、删（施工 X-30，2026-10-20 项目主人定一项管两样）。
    MemoryWrite,
    /// 给人发通知（施工 VL-1，`notice.post`）：核心照包、照那一句限流，照连接的语言换成字推给头。
    Notify,
}

impl Capability {
    /// 全部，照表的先后。
    pub const ALL: [Capability; 24] = [
        Capability::Tools,
        Capability::ToolsCommands,
        Capability::Commands,
        Capability::Widgets,
        Capability::ContextInject,
        Capability::ContextSystem,
        Capability::ToolGuard,
        Capability::ToolRewrite,
        Capability::EventsRead,
        Capability::EventsWrite,
        Capability::SessionsDrive,
        Capability::PackagesCall,
        Capability::Search,
        Capability::ModelDriver,
        Capability::ProviderKey,
        Capability::ActForExternal,
        Capability::LoginPage,
        Capability::Network,
        Capability::FsRead,
        Capability::FsWrite,
        Capability::AudioRecord,
        Capability::AudioPlay,
        Capability::MemoryWrite,
        Capability::Notify,
    ];

    /// 清单、协议上的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            Capability::Tools => "tools",
            Capability::ToolsCommands => "tools.commands",
            Capability::Commands => "commands",
            Capability::Widgets => "widgets",
            Capability::ContextInject => "context.inject",
            Capability::ContextSystem => "context.system",
            Capability::ToolGuard => "tool.guard",
            Capability::ToolRewrite => "tool.rewrite",
            Capability::EventsRead => "events.read",
            Capability::EventsWrite => "events.write",
            Capability::SessionsDrive => "sessions.drive",
            Capability::PackagesCall => "packages.call",
            Capability::Search => "search",
            Capability::ModelDriver => "model.driver",
            Capability::ProviderKey => "provider.key",
            Capability::ActForExternal => "act_for_external",
            Capability::LoginPage => "login.page",
            Capability::Network => "network",
            Capability::FsRead => "fs.read",
            Capability::FsWrite => "fs.write",
            Capability::AudioRecord => "audio.record",
            Capability::AudioPlay => "audio.play",
            Capability::MemoryWrite => "memory.write",
            Capability::Notify => "notify",
        }
    }

    /// 出厂的包声明了也不算批过、要人批的：`login.page`（施工 LP-1）、`provider.key`（施工 PK-1）。别的出厂的算批过。
    pub fn needs_person(self) -> bool {
        matches!(self, Capability::LoginPage | Capability::ProviderKey)
    }

    /// 照写法认；不认识的没有。
    pub fn parse(text: &str) -> Option<Capability> {
        Capability::ALL
            .into_iter()
            .find(|capability| capability.as_str() == text)
    }
}
