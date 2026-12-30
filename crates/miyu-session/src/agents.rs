//! 派子代理，执行器这一头（`internal/blueprint/agents.md` 第一条，`session/tools.md`「派子代理」，施工 7-5）：照父会话这一刻的
//! 样子填好一个子会话，经会话表的端口（[`SessionPort`]）造出来，再把交代作为父会话发来的话送进去，开它的第一轮。
//!
//! 一个会话一份 [`Agents`]：场所、第几层、父会话、有没有人能确认，造会话、载入时定。每一次调用照这一轮的工作目录、
//! 加进来的目录、派出去那一刻的权限造一个端口交给工具（[`Agents::for_call`]），编号从会话共用的那一串里领；父子之间留言的
//! 端口也照它造（`crate::messages`，施工 7-7）。
//!
//! 子会话用哪个模型（施工 8-8，`models.md`「怎么走」第三条第 4 条）：她写了池的（施工 8-8 补，只能是这个会话列着的），子会话
//! 记 `@<池>`；没写的，用父会话这时生效的引用（[`Inherit`]）。记进子会话 `session.created` 的 `model`。
//!
//! 列着哪几个池（施工 8-8 补，`models.md`「工具」）：造会话时照那时的配置拼进工具面上 `subagent` 的 `pool`（[`Agents::face`]），
//! 造会话、载入时再照快照读回（[`Agents::pools_in`]），存在 [`Agents::pools`]，整个会话不变。

use std::collections::BTreeMap;
use std::sync::Arc;

use miyu_config::Values;
use miyu_config::phrases::Label;
use miyu_kernel::event::{Effect, JobKind, JobStarted, Permission};
use miyu_kernel::id::{CallId, CommandId, JobId, SessionId, VenueId};
use miyu_kernel::origin::{By, Session};
use miyu_policy::features::Features;
use miyu_policy::memory::MemoryScope;
use miyu_policy::overrides::ToolOverride;
use miyu_policy::persona::PersonaFile;
use miyu_policy::preset::PresetFile;
use miyu_policy::{Choice, JOB_DEPTH, LazyGroup, ToolEntry};
use miyu_store::blob::Blobs;
use miyu_store::personas::Personas;
use miyu_tool::{
    AgentPort, BACKGROUND, Catalog, FORGET, KB_DELETE, KB_EDIT, KB_READ, KB_SAVE, KB_SEARCH,
    MEMORY_SEARCH, REMEMBER, Scope, is_subagent,
};

use crate::TARGET;
use crate::job_ids::JobIds;
use crate::loading::Loading;
use crate::spawn::{Lineage, SessionPort};

pub(crate) mod clicall;
mod spawner;

pub(crate) use spawner::Inherit;
use spawner::Spawner;

/// 本机这个场所（`protocol.md` 的 `session.create` 第 2 条）：它的会话能派子代理（场所会话另要造的时候关掉了沙盒，施工 VL-4）；
/// 回合索引也只收它的（施工 R-2 再补，`memory.rs`）。
pub(crate) const LOCAL: &str = "local";

/// 会话在哪：场所，和是不是群会话（施工 O-2 上：提供者的工具照它挑给私聊还是给群），造的时候关没关掉沙盒（施工 VL-4：
/// 派子代理照它）。
#[derive(Clone, Copy)]
pub(crate) struct Site<'a> {
    pub(crate) venue: &'a VenueId,
    pub(crate) group: bool,
    /// `session.created` 的 `sandbox` 写了 `false`：只有关起来的场所会话写得了。后来换开关不影响它。
    pub(crate) unsandboxed: bool,
}

/// 会话有什么（施工 K-1 下从 `memory` 一格扩出来）：记忆的范围，知识库给到哪一步。工具面照它给记忆的三件、知识库的五件。
#[derive(Clone, Copy)]
pub(crate) struct Holds {
    /// 记忆的范围：`off` 的不给记忆的三件。
    pub(crate) memory: MemoryScope,
    /// 知识库的几件给到哪一步（[`crate::knowledge::Shelves::reach`]）。
    pub(crate) knowledge: Reach,
}

/// 知识库的几件给到哪一步（`knowledge.md`「怎么走」第六条第 2 款、第七条第 2 款）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// 五件都给：查得到至少一个库。
    All,
    /// 只给 `kb_save`：一个都查不到、人格没收窄，好建第一个（施工 K-3，2026-10-12 项目主人定）。
    Save,
    /// 一件都不给：一个都查不到、人格收窄了（收窄成空的、列着的都还没有）。收窄了的建不了库，给了 `kb_save` 也写不进（施工
    /// K-3 修，验收手册待定 13，2026-10-15 项目主人定写也照收窄）。
    Nothing,
}

/// 一个会话派子代理要的：造子会话的端口，和子会话照抄的、会话里不变的几样。
pub(crate) struct Agents {
    /// 会话表交进来的端口。
    pub(crate) port: Arc<dyn SessionPort>,
    /// 这个会话：子会话的父。
    pub(crate) session: SessionId,
    /// 数据根（施工 3-9 六补）：带过去的附件落进收的那个会话自己的附件目录。
    pub(crate) root: miyu_store::root::DataRoot,
    /// 场所。
    pub(crate) venue: VenueId,
    /// 这个会话是第几层：主会话是 0。
    pub(crate) depth: u32,
    /// 父会话：子会话才有，留言发给它（施工 7-7）。
    pub(crate) parent: Option<SessionId>,
    /// 这个会话的默认工作区用哪个会话的（施工 5-14）：`session.created` 的 `workspace_from`，子会话照抄进自己的。
    pub(crate) workspace_from: Option<SessionId>,
    /// 有没有人能确认：快照里的。
    pub(crate) attended: bool,
    /// 回报的正文怎么截：快照里的（施工 7-4）。停掉子代理时交回的回报照它截，和子会话自己向上回报的一样。
    pub(crate) reports: miyu_kernel::session::Reports,
    /// 派子代理能选的池（施工 8-8 补）：快照里 `subagent` 的 `pool` 的 `enum`（[`Agents::pools_in`]），没有的是空的。
    pub(crate) pools: Vec<String>,
    /// 这个会话的预设（施工 P-2 上）：`session.created` 的，子会话没选的照抄（C5 的默认）。以前的会话没有。
    pub(crate) preset: Option<String>,
    /// 场所显示得了图片吗（施工 X-25）：子会话照抄。
    pub(crate) images: bool,
    /// 关起来的会话（施工 SU-4 中）：子会话照抄，场所会话派的子代理也关着。
    pub(crate) confined: bool,
    /// 派子代理能选的人格（施工 P-2 补）：同 `pools`，快照里 `subagent` 的 `persona` 的 `enum`（[`Agents::personas_in`]）。
    pub(crate) personas: Vec<String>,
    /// 资源目录（施工 A-F 中）：派 fork 子代理时读占位那一句、交代前面的外壳。
    pub(crate) resources: miyu_store::resources::ResourceRoot,
    /// 这个会话自己是 fork 出来的（施工 A-F 中）：不能再 fork。
    pub(crate) forked: bool,
}

/// 工具面上 `subagent` 那两个参数能选的（施工 8-8 补、P-2 补）：池照这时的配置，人格照这台机器上这时有的。
pub(crate) struct Offers {
    pub(crate) pools: Vec<Choice>,
    pub(crate) personas: Vec<Choice>,
    /// 脚本里能不能调，人改的那一层（施工 M-2）。
    pub(crate) clicall: Loading,
    /// 主人写的工具说明的覆盖（施工 OV-1 上）：工具名到叠好的那一份；没写的没有。
    pub(crate) overrides: Arc<BTreeMap<String, ToolOverride>>,
}

impl Offers {
    /// 照这时的配置 `values`、能选的人格 `personas`（[`persona_choices`]）。
    pub(crate) fn of(values: &Values, personas: Vec<Choice>) -> Offers {
        Offers {
            pools: choices(values),
            personas,
            clicall: Loading::clicall_of(values),
            overrides: Arc::default(),
        }
    }

    /// 带上主人写的工具说明的覆盖（施工 OV-1 上）。
    #[must_use]
    pub(crate) fn overriding(mut self, overrides: Arc<BTreeMap<String, ToolOverride>>) -> Offers {
        self.overrides = overrides;
        self
    }
}

/// 这台机器上这时能选的人格（施工 P-10，2026-10-17 项目主人定）：照编号排，每个带上名字和简单描述（[`persona_choice`]）。
/// 只列 `persona.toml` 写了 `subagent = true` 的（施工 P-10 补，同池的 `subagent`）：没写的、叠不成的不列，一个都没有的工具面
/// 上拿掉 `persona`。
pub(crate) fn persona_choices(personas: &Personas) -> Vec<Choice> {
    personas
        .ids()
        .into_iter()
        .filter_map(|id| {
            let found = personas.find(&id).ok()?;
            (found.file.subagent == Some(true)).then(|| persona_choice(id, &found.file))
        })
        .collect()
}

/// 一个人格给模型看的那一行（施工 P-10）：`<名字> — <简单描述>`；没写简单描述的只有名字，名字也没写的只有简单描述，两样都
/// 没有的没有这一句（那一行只有编号）。照英文挑（语言表的没有英文挑别的，`Label::pick`）；换行换成空格，一个人格一行。
pub(crate) fn persona_choice(id: String, file: &PersonaFile) -> Choice {
    let said = |label: Option<&Label>| {
        label
            .and_then(|label| label.pick("en"))
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty())
    };
    let name = said(file.name.as_ref());
    let summary = said(file.summary.as_ref());
    let description = match (name, summary) {
        (Some(name), Some(summary)) => Some(format!("{name} — {summary}")),
        (name, summary) => name.or(summary),
    };
    Choice {
        name: id,
        description,
    }
}

impl Agents {
    /// 会话能不能派子代理（`agents.md` 第一条第 5、6 条）：在本机，或者是造的时候关掉了沙盒的场所会话（`unsandboxed`，施工
    /// VL-4），还没到深度上限（[`JOB_DEPTH`]）。别的场所会话（群）里不能派；到了上限的，子会话再往下就超了。造会话时照它定
    /// 工具面里有没有 `subagent`：开关后来才关掉的不补，后来开回来的照留，不可信的那一轮派的时候由权限策略挡（`guard.rs`）。
    pub(crate) fn allowed(venue: &VenueId, unsandboxed: bool, lineage: Option<&Lineage>) -> bool {
        (venue.as_str() == LOCAL || unsandboxed) && Agents::depth_of(lineage) < JOB_DEPTH
    }

    /// 会话能不能列别的会话（施工 C-3，`cross-session.md` 第九条）：本机的主会话才能。子会话的事经它的父会话，群里的人不可信，
    /// 不能经她看人的会话。造会话时照它定工具面里有没有 `sessions`，每次调用照它给不给列会话的端口。
    pub(crate) fn lists_sessions(venue: &VenueId, parent: Option<&SessionId>) -> bool {
        venue.as_str() == LOCAL && parent.is_none()
    }

    /// 会话能不能问人（施工 D-2）：有人能回答（`attended`）的本机主会话。子会话问父会话，`miyu ask`、群里没有提问的界面。
    /// 造会话时照它定工具面里有没有 `ask_user`，执行器照它给不给提问的端口。
    pub(crate) fn asks(venue: &VenueId, parent: Option<&SessionId>, attended: bool) -> bool {
        attended && Agents::lists_sessions(venue, parent)
    }

    /// 造会话时定的工具面（施工 7-5、7-7、C-3、C-5）：目录里每件工具的规格换成快照里的写法。给哪种会话照工具自己声明的范围
    /// （施工 XG-2 上，`miyu_tool::Scope`，原来照下面这几件的名字特判，现在写在它们的说明文件里）：不能派子代理的会话不给
    /// `subagent`；场所会话（群）不给 `send_message`：它没有父，也派不了子代理，给了只会被 `not-here.txt` 拒；造的时候关掉了沙盒的
    /// 场所会话给（范围 `tree`，施工 VL-4）：接着给自己派的子代理留言、子代理给父会话留言要它，别的会话照旧发不了。到了
    /// 深度上限的子会话照样有 `send_message`，能发给父、能发给别的会话，只是不能派子代理。只有本机的主会话有 `sessions`
    /// （[`Agents::lists_sessions`]）。`session_usage` 只给本机的会话（施工 8-15）：群里的人不可信，花了多少钱是主人的事。
    /// 工具面造会话时定，一个会话里不变，给了只会被拒的不给（`agents.md` 第一条第 6 条）。
    /// `subagent` 的 `pool` 照这时的配置 `values` 填上能选的池（施工 8-8 补：`miyu_models::pools::offered`，一个都没有的拿掉
    /// 这个参数）；`persona` 照 `offers` 填上这台机器上有的人格（施工 P-2 补）。`ask_user` 只给能问人的会话（[`Agents::asks`]，施工 D-2）。
    /// 有预设的照它筛（施工 P-2 中；施工 F-3 上起照功能）：工具归的功能没开的、单件关掉的不给
    /// （[`PresetFile::keeps`]）；归哪个功能照预设旁边交来的装了的功能认，认不出的照它的包；目录里没记包的当基础系统。
    /// 后台运行关着的（[`Agents::foreground`]，施工 T-1 上）`shell` 拿掉放到后台那一项，`subagent` 换前台的说明（施工 T-1 下）。
    /// 有脚本里能调的工具的，`shell` 的说明末尾接上怎么用的那一段（施工 M-4，[`clicall::describe`]）；预设关了「脚本调工具」的
    /// 每件都当不能调（施工 M-6，[`clicall::on`]）。
    pub(crate) fn face(
        tools: &Catalog,
        site: Site<'_>,
        lineage: Option<&Lineage>,
        offers: &Offers,
        attended: bool,
        holds: Holds,
        preset: Option<(&PresetFile, Option<&Features>)>,
    ) -> Vec<ToolEntry> {
        let venue = site.venue;
        let spawns = Agents::allowed(venue, site.unsandboxed, lineage);
        let local = venue.as_str() == LOCAL;
        let asks = Agents::asks(venue, lineage.map(|lineage| &lineage.parent), attended);
        let lists = Agents::lists_sessions(venue, lineage.map(|lineage| &lineage.parent));
        let foreground = Agents::foreground(preset.map(|(file, _)| file));
        // 别的平台专用的工具（施工 IM-3、IM-7）：场所会话里，平台和场所编号的前缀对不上的。
        let foreign = |name: &str| {
            !local
                && tools
                    .get(name)
                    .and_then(|tool| tool.platform())
                    .is_some_and(|platform| {
                        venue.as_str().split_once(':').map(|(prefix, _)| prefix) != Some(platform)
                    })
        };
        // 「脚本调工具」关着的预设（施工 M-6）：每件都当不能在脚本里调。
        let scripted = clicall::on(preset.map(|(file, _)| file));
        // 照工具自己声明的范围筛（施工 XG-2 上，`internal/designs/64-工具职能.md` 第五节）：只多拿掉，别处原有的限制照旧算。
        let in_scope = |scope: Scope| match scope {
            Scope::Any => true,
            Scope::Local => local,
            Scope::LocalMain => lists,
            Scope::LocalMainAttended => asks,
            Scope::Spawn => spawns,
            Scope::Tree => local || site.unsandboxed,
        };
        let mut face = tools
            .specs()
            .filter(|spec| in_scope(spec.scope))
            // 记忆的三件给记忆开着的会话（施工 R-3 中、下，`memory.md`「工具」）：本机的、场所的都给，挑法照谁在听（施工
            // R-13 下）；子会话的范围一律 `off`（17 第二节）。
            .filter(|spec| {
                holds.memory != MemoryScope::Off
                    || ![REMEMBER, FORGET, MEMORY_SEARCH].contains(&spec.name.as_str())
            })
            // 知识库的搜、读、改、删给查得到至少一个库的会话（施工 K-1 下、K-3，`knowledge.md`「怎么走」第六条）：本机的、
            // 场所的、子会话都给，还照预设。新建那一件 `kb_save` 一个库都没有也给，好建第一个（施工 K-3，2026-10-12 项目主人定）；
            // 人格收窄了的建不了库，一个都查不到的也不给它（施工 K-3 修）。
            .filter(|spec| match holds.knowledge {
                Reach::All => true,
                Reach::Save => {
                    ![KB_SEARCH, KB_READ, KB_EDIT, KB_DELETE].contains(&spec.name.as_str())
                }
                Reach::Nothing => {
                    ![KB_SEARCH, KB_READ, KB_SAVE, KB_EDIT, KB_DELETE].contains(&spec.name.as_str())
                }
            })
            // 提供者的工具照它给哪种会话挑（施工 O-2 上）。
            .filter(|spec| {
                tools
                    .get(&spec.name)
                    .and_then(|tool| tool.venues())
                    .is_none_or(|venues| {
                        if local {
                            venues.local
                        } else if site.group {
                            venues.group
                        } else {
                            venues.private
                        }
                    })
            })
            // 平台专用的工具只给那个平台的场所（施工 IM-3）：`tg:` 的群里不给 `qq_*`；本机的会话照给。本机也给的
            // （`venues.local`）别的平台的场所也给（施工 IM-7，2026-12-08 项目主人定：Discord 里也查得了 QQ 的聊天）。
            .filter(|spec| {
                !foreign(&spec.name)
                    || tools
                        .get(&spec.name)
                        .and_then(|tool| tool.venues())
                        .is_some_and(|venues| venues.local)
            })
            .filter(|spec| {
                preset.is_none_or(|(preset, features)| {
                    let package = tools.package_of(&spec.name).unwrap_or(&spec.name);
                    let feature = features
                        .and_then(|features| features.of_tool(package, &spec.name))
                        .unwrap_or(package);
                    match foreign(&spec.name) {
                        true => preset.keeps_elsewhere(feature, package, &spec.name),
                        false => preset.keeps(feature, package, &spec.name),
                    }
                })
            })
            .map(|spec| {
                let tool = tools.get(&spec.name);
                let mut entry = ToolEntry {
                    name: spec.name.clone(),
                    description: spec.description.clone(),
                    parameters: spec.parameters.clone(),
                    access: spec.access.clone(),
                    clicall: scripted && offers.clicall.clicall(&spec.name, spec.clicall),
                    runs_commands: tool.is_some_and(|tool| tool.runs_commands()),
                    command_only: tool.is_some_and(|tool| tool.command_only()),
                    role: spec.role,
                    package: tools.package_of(&spec.name).map(str::to_string),
                    lazy_group: None,
                };
                if let Some((preset, _)) = preset
                    && (preset.auto_lazy == Some(true) || !preset.lazy.is_empty() || !preset.lazy_tools.is_empty())
                    && tools.provided(&entry.name)
                    && entry.can_defer()
                {
                    entry.lazy_group = match preset.lazy_tools.get(&entry.name) {
                        Some(true) => Some(LazyGroup::Individual {}),
                        Some(false) => None,
                        None => miyu_tool::mcp_service(&entry.name)
                            .map(|service| format!("mcp-{service}"))
                            .or_else(|| entry.package.clone())
                            .filter(|key| preset.lazy.get(key).copied().unwrap_or_else(|| {
                                preset.auto_lazy == Some(true) && !tools.frequent(&entry.name)
                            }))
                            .map(LazyGroup::Group),
                    };
                }
                // 主人写的覆盖（施工 OV-1 上）：换不进的（参数格式里没有那个参数）照出厂的，记一行。
                if let Some(written) = offers.overrides.get(&spec.name)
                    && let Err(why) = written.apply(&mut entry)
                {
                    tracing::warn!(target: "miyu::session", tool = spec.name.as_str(), why = why.as_str(), "tool override not applied");
                }
                if is_subagent(&spec.name) {
                    entry.offer(POOL, &offers.pools);
                    entry.offer(PERSONA_PARAMETER, &offers.personas);
                }
                // 只在有后台时才给的参数照工具自己声明的去掉（施工 BS-1 上，原来照名字认 `shell`）。
                for parameter in tool
                    .filter(|_| foreground)
                    .map(|tool| tool.background_parameters())
                    .unwrap_or_default()
                {
                    entry.without(parameter);
                }
                // 在后台跑的工具换前台的说法（施工 T-1 下）：`subagent` 派出去等它报回来。
                if let Some(said) = foreground
                    .then(|| tools.get(&spec.name))
                    .flatten()
                    .and_then(|tool| tool.foreground_description())
                {
                    entry.description = said.to_string();
                }
                entry
            })
            .collect::<Vec<_>>();
        clicall::describe(tools, &mut face);
        face
    }

    /// 预设 `preset` 关了后台运行没有（施工 T-1 上，设计 30 第三节第 7 条）：关了的会话没有后台，快照记 `foreground`、`shell`
    /// 不放到后台。没有预设的照开着。
    pub(crate) fn foreground(preset: Option<&PresetFile>) -> bool {
        preset.is_some_and(|file| !file.opens(BACKGROUND))
    }

    /// 快照的工具面 `face` 上派子代理能选的池（施工 8-8 补）：`subagent` 的 `pool` 的 `enum`。没有这件、
    /// 没有这一格的（以前造的会话、不能派的会话）是空的。
    pub(crate) fn pools_in(face: &[ToolEntry]) -> Vec<String> {
        face.iter()
            .find(|entry| is_subagent(&entry.name))
            .map(|entry| entry.offered(POOL))
            .unwrap_or_default()
    }

    /// 快照的工具面 `face` 上派子代理能选的人格（施工 P-2 补）：同 [`Agents::pools_in`]，`persona` 的 `enum`。
    pub(crate) fn personas_in(face: &[ToolEntry]) -> Vec<String> {
        face.iter()
            .find(|entry| is_subagent(&entry.name))
            .map(|entry| entry.offered(PERSONA_PARAMETER))
            .unwrap_or_default()
    }

    /// 第几层照 `lineage` 算：主会话没有，是 0。
    pub(crate) fn depth_of(lineage: Option<&Lineage>) -> u32 {
        lineage.map_or(0, |lineage| lineage.depth)
    }

    /// 交给一次调用的端口：编号从 `ids` 领，子会话在这一轮的工作目录 `cwd`、加进来的目录 `dirs` 里，权限照派出去那一刻
    /// 实际的 `permission`，模型照 `inherit`（施工 8-8），交代带的附件存进 `blobs`（这个会话的，施工 C-9）。fork 子代理从
    /// 这次调用 `call` 那一步分叉（施工 A-F 中）。
    #[allow(clippy::too_many_arguments, reason = "一次调用的几样，各管各的")]
    pub(crate) fn for_call(
        self: &Arc<Agents>,
        call: CallId,
        ids: Arc<JobIds>,
        (cwd, dirs): (String, Vec<String>),
        permission: Permission,
        inherit: Inherit,
        blobs: Blobs,
    ) -> Arc<dyn AgentPort> {
        Arc::new(Spawner {
            agents: Arc::clone(self),
            call,
            ids,
            cwd,
            dirs,
            permission,
            inherit,
            blobs,
        })
    }
}

/// `subagent` 上填池的那个参数（施工 8-8 补）。
const POOL: &str = "pool";

/// `subagent` 上填人格的那个参数（施工 P-2 补）。
const PERSONA_PARAMETER: &str = "persona";

/// 照这时的配置 `values`，派子代理能选的池写成工具面要的样子。
fn choices(values: &Values) -> Vec<Choice> {
    miyu_models::pools::offered(values)
        .into_iter()
        .map(|offer| Choice {
            name: offer.name,
            description: offer.description,
        })
        .collect()
}

/// 一份结果的效果里派出去的子代理：任务编号和子会话（施工 7-5 补）。后台命令、没有子会话的不算。
pub(crate) fn spawned_in(effects: &[Effect]) -> Vec<(JobId, SessionId)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::JobStarted(JobStarted {
                job,
                what: JobKind::Agent,
                session: Some(child),
                ..
            }) => Some((job.clone(), child.clone())),
            _ => None,
        })
        .collect()
}

impl Agents {
    /// 停掉一个没人管的子会话（施工 7-5 补）：派到一半被掐掉的，派完了结果却没人要的（调用已经被掐掉，`tools/back.rs`）。
    /// 在别的任务里发，不等；核心正在停、没有运行时的不发，父会话下次载入时照样收掉它（第一条第 8 条）。
    pub(crate) fn stop_unclaimed(&self, job: &JobId, child: SessionId) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let port = Arc::clone(&self.port);
        let id = command_id(&self.session, job, "/stop");
        let by = By::Session(Session {
            id: self.session.clone(),
        });
        tracing::info!(target: TARGET, job = job.to_string().as_str(), child = child.as_str(), "unclaimed subagent stopped");
        runtime.spawn(async move {
            if let Err(error) = port.stop(child, id, by).await {
                tracing::warn!(target: TARGET, error = error.as_str(), "unclaimed subagent not stopped");
            }
        });
    }
}

/// 父会话发给子会话的命令编号：`<父会话>/<任务编号><后缀>`。父会话的编号整个数据根里不重，任务编号一个会话里不重，
/// 所以它在哪儿都不重。任务编号带着前缀（施工 7-1 补）也还短：段数有深度上限管着（出厂的上限下，子代理的编号至多五段），
/// 每一段是派过的第几个，离命令编号的 128 个字节远着。
pub(crate) fn command_id(parent: &SessionId, job: &JobId, suffix: &str) -> CommandId {
    CommandId::parse(&format!("{parent}/{job}{suffix}"))
        .unwrap_or_else(|e| unreachable!("会话编号、任务编号都短，合命令编号的写法：{e}"))
}

/// 子会话在父会话里的任务编号（施工 7-6）：从造它的命令编号 `<父会话>/<编号>`（`session.created` 的 `cause`）读回来。
/// 不是这个样子的（不是派出来的）没有。向上回报照它补上任务编号（施工 7-6），会话表删一个子会话时也照它认出父会话里的
/// 那个任务（施工 3-8 三补），它领的号照它带前缀（施工 7-1 补，`JobIds`）。
pub fn job_in(parent: &SessionId, command: &CommandId) -> Option<JobId> {
    let job = command
        .as_str()
        .strip_prefix(parent.as_str())?
        .strip_prefix('/')?;
    JobId::parse(job).ok()
}

#[cfg(test)]
mod tests;
