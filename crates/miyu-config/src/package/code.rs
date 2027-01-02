//! 清单读不成时的代码（施工 9-1 上；施工 F-1 从 `package.rs` 挪出来：那边放不下了）。

/// 问题的代码：给人看的那一句照它在 `core/human/<语言>.json` 的 `package-problems/<code>` 找。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// 读不成 TOML。
    Syntax,
    /// 不认识的表。
    UnknownTable,
    /// 该是表的不是表。
    NotATable,
    /// 表里不认识的键。
    UnknownKey,
    /// 少了必写的：`[package]` 或者某一格。
    MissingKey,
    /// 这张表、这一格不给这种包（`kinds::tables`；`required` 只给内置包）。
    WrongKind,
    /// `[process]`、`[check]` 要有 `[command]`。
    NeedsCommand,
    /// 程序表写了不止一张（施工 F-8 上补，设计 31 第二节第 2 条）：`[ui]`、`[process]`、`[builtin]`、`[worker]` 至多一张。
    TwoPrograms,
    /// `protocol` 不是两个非负整数、最低不大于最高。
    BadProtocol,
    /// 该是字的不是字。
    NotText,
    /// 该是字的数组的不是。
    NotTexts,
    /// 该是「语言到一句话」的不是表。
    NotPhrases,
    /// 不认识的语言。
    UnknownLanguage,
    /// 某种语言那一句空了、不是字。
    EmptyPhrase,
    /// 子命令名的写法不对。
    BadCommandName,
    /// 程序名带了路径、是空的。
    BadProgram,
    /// `start` 不是 `manual`、`always`。
    BadStart,
    /// 按需启动的时长或能力组合不合规（施工 LL-2）。
    BadProcessIdle,
    /// `opens` 里的页名写法不对。
    BadPage,
    /// `pages_dir` 不是包文件夹里的相对目录（施工 G-15 起相对包文件夹）。
    BadPagesDir,
    /// 子命令名被先读到的包占了（`miyu-store` 认）。
    CommandTaken,
    /// 编号是数据根里保留的名字（设计 55 第三节第 3 条，施工 FH-3，`miyu-store` 认）：`detail` 是编号。
    ReservedId,
    /// 配置项的名字写法不对。
    BadSettingName,
    /// 配置项的 `type` 不认识。
    BadType,
    /// 列表的 `element` 不认识、是列表、不是字（施工 9-1 补）。
    BadElement,
    /// 默认值不合类型、不在选项里，密钥写了默认值。
    BadDefault,
    /// 选项少于两个、有重复、不是字。
    BadChoices,
    /// 组的 `shown_when` 写错了（施工 SG-1）：不是一项对一个值或者几个值；指的不是这个包自己的一项、在这一组里面、
    /// 不是选项也不是带 `choices_from` 的文字项（施工 SW-1）；指选项的值不是它的选项。
    BadShownWhen,
    /// 项的 `choices_from` 写错了（施工 SG-2）：不是普通的 `text`（几行字、列表的元素、一组字段的字段）；方法名不是字、
    /// 写法不对。
    BadChoicesFrom,
    /// `effort` 项的 `model` 写错了（施工 PC-5）：没写、不是字；指的不在这个包里、不是 `type = "model"`、是它自己、是列表、
    /// 是一组字段里的字段。
    BadEffortModel,
    /// 设置引用写错了（施工 PK-11）：`from` 不是 `<前缀>.<名字>`、同一项引用了两次、有引用却没写 `[depends]`；装的时候
    /// 指的不是 `[depends]` 里装着的包的前缀、那个包没有这一项、写了 `type` 和那一项的不一样。
    BadSettingRef,
    /// 一组字段的 `title` 不是它的 `text`、`name`、`option` 字段（施工 PC-2）。
    BadTitle,
    /// `min`、`max` 不是整数、最小大于最大。
    BadRange,
    /// `layers` 不是只写着 `system`。
    BadLayers,
    /// `applies` 不认识。
    BadApplies,
    /// `hidden` 不是开关。
    NotBool,
    /// 包的编号和核心自己的模块撞了：它的配置项一项都不收（核心起来时、`miyu check` 认）。
    SettingsTaken,
    /// `[process] capabilities` 里有不认识的、重复的名字（施工 9-4 下上）。
    BadCapability,
    /// 功能的编号写法不对（施工 F-1）。
    BadFeature,
    /// 功能下的工具名写法不对、同一个包里列了两次（施工 F-1）。
    BadTool,
    /// `[connection] platform` 写法不对（施工 F-1）。
    BadPlatform,
    /// `[depends]`、`[recommends]` 里有写法不对、重复的包编号（施工 F-1）。
    BadDependency,
    /// 功能的编号被先读到的包占了（施工 F-1，`miyu-store` 认）。
    FeatureTaken,
    /// 清单是内置包，核心里没编进它的代码（施工 F-2，核心起来时认）。
    NotBuiltIn,
    /// `[package] icon` 不是 Lucide 图标名的写法（施工 F-6 上）。
    BadIcon,
    /// `[package] logo` 不是包目录里一个 `.png`、`.webp` 的相对路径（施工 F-18 上）。
    BadLogo,
    /// `[page] dir` 不是包目录里的相对目录（施工 F-6 上）。
    BadPageDir,
    /// `[page]` 两样都写了 `dir`、`server`，`server` 不是 `true`，不是扩展写了 `server`（施工 BP-1）。
    BadPageSource,
    /// `[mascot] model` 不是包目录里的相对路径（施工 F-7）。
    BadMascotModel,
    /// 终端主题文件（`[theme.tui] file`）不是包目录里的相对路径（施工 F-16、TH-1）。
    BadThemeFile,
    /// `[theme.web] dir` 不是包目录里的相对目录（施工 TH-1）。
    BadThemeDir,
    /// `[web] dir` 不是包目录里的相对目录（施工 WB-2）。
    BadWebDir,
    /// `[export] methods` 里有不是方法名的、重复的（施工 X-18）。
    BadExport,
    /// `[[mcp]]` 写错了（施工 X-2）：服务名、命令、环境变量、给哪种会话、时限，同一个包里服务名重了。
    BadMcp,
    /// `[[slash]]` 写错了（施工 X-14 下）：命令名、说明、提示、给哪种会话，同一个包里重了，没声明 `commands` 能力。
    BadSlash,
    /// `[[search]]` 写错了（施工 N-5）：编号、名字，同一个包里重了，没声明 `search` 能力。
    BadSearch,
    /// `[guard]` 写错了（施工 HK-1）：工具名、访问类别、时限，两样都没写，没声明 `tool.guard` 能力。
    BadGuard,
    /// `[[driver]]` 写错了（施工 MD-1）：驱动名、缓存类型、要不要 key、看不看图，同一个包里重了，和 `model.driver` 能力对不上。
    BadDriver,
    /// `[provider_key]` 写错了（施工 PK-1）：`catalog` 少了、不合名字的写法，写了别的格，和 `provider.key` 能力对不上。
    BadProviderKey,
    /// `[after]` 写错了（施工 HK-2）：工具名、访问类别，两样都没写，没声明 `events.read` 能力。
    BadAfter,
    /// `[[side]]` 写错了（施工 Q-3）：编号、档位、名字、说明，同一个包里重了。
    BadSide,
    /// `[[purpose]]` 写错了（施工 UP-3）：编号不合用途的写法、少了，少了名字，同一个包里重了。
    BadPurpose,
    /// `[tray]` 写错了（施工 TR-2）：没写 `[page]`，写了 `name` 以外的格（托盘入口只能打开这个包自己的后台页）。
    BadTray,
    /// `[package] author` 不是一行 1 到 100 个字（施工 F-12）。
    BadAuthor,
    /// `[package] upstream` 不是 `https://` 开头的网址（施工 F-12）。
    BadUpstream,
    /// `[package] license` 不是一行 1 到 100 个字（施工 PV-3）。
    BadLicense,
    /// `[[widget]]` 写错了（施工 X-15 上）：编号、位置、标题、范围、命令名，同一个包里重了、太多，没声明 `widgets` 能力。
    BadWidget,
    /// `[content.<包>]` 写错了（施工 X-22）：不是包的编号、不是表、`dir` 不是包目录里的相对目录。
    BadContent,
    /// `[status_words]` 写错了（施工 RW-1）：一个词都没有，词是空的、太长、太多，档的 `after` 不是不小于 0 的整数、重了、太多。
    BadStatusWords,
    /// `[package] needs` 里有不认识的、重复的词（施工 X-25）。
    BadNeeds,
    /// `[package] groups` 里的组名写法不对、重复，或者不在出厂的组表里（施工 BS-1 上中）。
    BadGroup,
    /// `[package] prefix` 的写法不像包编号（施工 PN-1）。
    BadPrefix,
    /// 前缀已经被先读到的包占了（施工 PN-1，设计 48 第二节第 3 条）：`detail` 是前缀。
    PrefixTaken,
    /// `[package] targets` 里有不认识的、重复的系统（施工 G-1）。
    BadTargets,
    /// `[package] systems` 里有不认识的、重复的系统，或者 `targets` 里有一种的系统不在里面（施工 PL-2）。
    BadSystems,
    /// `[providers.<编号>]` 写错了（施工 PV-4）：编号不合写法、驱动不是内置的也不是这个包声明的、地址不是字。
    BadProvider,
    /// `[package] miyu` 不是三段数字的版本（施工 X-31）。
    BadMiyu,
    /// 要比这一版新的 Miyu（施工 X-31）：`detail` 是清单写的版本。读清单时先比它，比不过的不再往下读。
    NeedsNewerMiyu,
}

impl Code {
    /// 协议、给人看的字里的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Syntax => "syntax",
            Code::UnknownTable => "unknown_table",
            Code::NotATable => "not_a_table",
            Code::UnknownKey => "unknown_key",
            Code::MissingKey => "missing_key",
            Code::WrongKind => "wrong_kind",
            Code::NeedsCommand => "needs_command",
            Code::TwoPrograms => "two_programs",
            Code::BadProtocol => "bad_protocol",
            Code::NotText => "not_text",
            Code::NotTexts => "not_texts",
            Code::NotPhrases => "not_phrases",
            Code::UnknownLanguage => "unknown_language",
            Code::EmptyPhrase => "empty_phrase",
            Code::BadCommandName => "bad_command_name",
            Code::BadProgram => "bad_program",
            Code::BadStart => "bad_start",
            Code::BadProcessIdle => "bad_process_idle",
            Code::BadPage => "bad_page",
            Code::BadPagesDir => "bad_pages_dir",
            Code::CommandTaken => "command_taken",
            Code::ReservedId => "reserved_id",
            Code::BadSettingName => "bad_setting_name",
            Code::BadType => "bad_type",
            Code::BadElement => "bad_element",
            Code::BadDefault => "bad_default",
            Code::BadChoices => "bad_choices",
            Code::BadShownWhen => "bad_shown_when",
            Code::BadChoicesFrom => "bad_choices_from",
            Code::BadEffortModel => "bad_effort_model",
            Code::BadSettingRef => "bad_setting_ref",
            Code::BadTitle => "bad_title",
            Code::BadRange => "bad_range",
            Code::BadLayers => "bad_layers",
            Code::BadApplies => "bad_applies",
            Code::NotBool => "not_bool",
            Code::SettingsTaken => "settings_taken",
            Code::BadCapability => "bad_capability",
            Code::BadFeature => "bad_feature",
            Code::BadTool => "bad_tool",
            Code::BadPlatform => "bad_platform",
            Code::BadDependency => "bad_dependency",
            Code::FeatureTaken => "feature_taken",
            Code::NotBuiltIn => "not_built_in",
            Code::BadIcon => "bad_icon",
            Code::BadLogo => "bad_logo",
            Code::BadPageDir => "bad_page_dir",
            Code::BadPageSource => "bad_page_source",
            Code::BadMascotModel => "bad_mascot_model",
            Code::BadThemeFile => "bad_theme_file",
            Code::BadThemeDir => "bad_theme_dir",
            Code::BadWebDir => "bad_web_dir",
            Code::BadExport => "bad_export",
            Code::BadMcp => "bad_mcp",
            Code::BadSlash => "bad_slash",
            Code::BadSearch => "bad_search",
            Code::BadGuard => "bad_guard",
            Code::BadDriver => "bad_driver",
            Code::BadProviderKey => "bad_provider_key",
            Code::BadAfter => "bad_after",
            Code::BadSide => "bad_side",
            Code::BadPurpose => "bad_purpose",
            Code::BadTray => "bad_tray",
            Code::BadAuthor => "bad_author",
            Code::BadUpstream => "bad_upstream",
            Code::BadLicense => "bad_license",
            Code::BadWidget => "bad_widget",
            Code::BadContent => "bad_content",
            Code::BadStatusWords => "bad_status_words",
            Code::BadNeeds => "bad_needs",
            Code::BadGroup => "bad_group",
            Code::BadPrefix => "bad_prefix",
            Code::PrefixTaken => "prefix_taken",
            Code::BadTargets => "bad_targets",
            Code::BadSystems => "bad_systems",
            Code::BadProvider => "bad_provider",
            Code::BadMiyu => "bad_miyu",
            Code::NeedsNewerMiyu => "needs_newer_miyu",
        }
    }

    /// 全部代码：给人看的字的门禁照它查三种语言都有。
    pub const ALL: [Code; 76] = [
        Code::Syntax,
        Code::UnknownTable,
        Code::NotATable,
        Code::UnknownKey,
        Code::MissingKey,
        Code::WrongKind,
        Code::NeedsCommand,
        Code::TwoPrograms,
        Code::BadProtocol,
        Code::NotText,
        Code::NotTexts,
        Code::NotPhrases,
        Code::UnknownLanguage,
        Code::EmptyPhrase,
        Code::BadCommandName,
        Code::BadProgram,
        Code::BadStart,
        Code::BadProcessIdle,
        Code::BadPage,
        Code::BadPagesDir,
        Code::CommandTaken,
        Code::ReservedId,
        Code::BadSettingName,
        Code::BadType,
        Code::BadElement,
        Code::BadDefault,
        Code::BadChoices,
        Code::BadShownWhen,
        Code::BadChoicesFrom,
        Code::BadEffortModel,
        Code::BadSettingRef,
        Code::BadTitle,
        Code::BadRange,
        Code::BadLayers,
        Code::BadApplies,
        Code::NotBool,
        Code::SettingsTaken,
        Code::BadCapability,
        Code::BadFeature,
        Code::BadTool,
        Code::BadPlatform,
        Code::BadDependency,
        Code::FeatureTaken,
        Code::NotBuiltIn,
        Code::BadIcon,
        Code::BadLogo,
        Code::BadPageDir,
        Code::BadPageSource,
        Code::BadMascotModel,
        Code::BadThemeFile,
        Code::BadThemeDir,
        Code::BadWebDir,
        Code::BadExport,
        Code::BadMcp,
        Code::BadSlash,
        Code::BadSearch,
        Code::BadGuard,
        Code::BadDriver,
        Code::BadProviderKey,
        Code::BadAfter,
        Code::BadSide,
        Code::BadPurpose,
        Code::BadTray,
        Code::BadAuthor,
        Code::BadUpstream,
        Code::BadLicense,
        Code::BadWidget,
        Code::BadContent,
        Code::BadStatusWords,
        Code::BadNeeds,
        Code::BadGroup,
        Code::BadPrefix,
        Code::PrefixTaken,
        Code::BadTargets,
        Code::BadSystems,
        Code::BadProvider,
    ];
}
