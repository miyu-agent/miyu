//! 快照里的工具面（施工 4-1）：照名字排好，每件带访问类别。造策略时拆成两份：组装器的工具面（进 tools
//! 数组的名字、说明、参数格式），内核的工具规则（查调用、修正参数用的访问类别和参数格式）。执行器替工具
//! 写的两句也从快照里拿（施工 4-2）。一个参数照会话开局时的配置填上能选的几个，在 [`choice`]（施工 8-8 补：`subagent` 的
//! `pool`）。

use std::collections::BTreeMap;

use miyu_kernel::event::Said;
use miyu_kernel::raw::RawJson;
use miyu_kernel::request::ToolSpec;
use miyu_kernel::template::{Template, TemplateError};
use miyu_kernel::tool::{Access, Role, ToolRule, Worded};
use serde::{Deserialize, Serialize};

use crate::snapshot::{BuildError, Snapshot};

pub(crate) mod choice;
pub(crate) mod lazy;

pub use choice::Choice;

/// 预设如何选中这件工具（施工 LL-3、LL-5）。旧快照里的字符串仍按手动组估算。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum LazyGroup {
    /// 按组或自动选择，要比较候选数量和声明大小。
    Group(String),
    /// 自动候选跨包共用一次估算。保留来源，和手动指定的组区分。
    Automatic {
        /// 软件包或 MCP 服务的组名。
        group: String,
    },
    /// 人在预设里逐件选中，组里只有这一件也按需查询。
    Individual {},
}

/// 工具面上的一件：名字、说明、参数格式、访问类别，照这个先后写进快照。说明和参数格式原样进 tools
/// 数组，一个字节不改。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolEntry {
    /// 工具名。
    pub name: String,
    /// 给模型看的说明。
    pub description: String,
    /// 参数的 JSON Schema，原样的 JSON。
    pub parameters: RawJson,
    /// 访问类别。
    pub access: Access,
    /// 脚本里能调（施工 M-2，`39-脚本调工具.md` 第三节）：来处写的、人在配置里改过的，算好了写进来。没有的不写，以前造
    /// 的快照读成不能：字节和以前一样，以前的会话里一件都不开（2026-10-20 项目主人定）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clicall: bool,
    /// 跑命令的工具（施工 BS-1 上，`miyu_tool::Tool::runs_commands`）：组工具面时照目录写进来，拼 system 时照它判通道开不开。
    /// 没有的不写，以前造的快照读成不是：以前的快照不再重拼 system，字节不受影响。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub runs_commands: bool,
    /// 不上工具面（施工 BS-1 中，`miyu_tool::Tool::command_only`）：不写进 tools 数组，内核照它只让核心自带的命令经通道调。没有的
    /// 不写，以前造的快照读成上工具面：以前的会话照旧带着这几件，字节不变。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub command_only: bool,
    /// 职能（施工 XG-2 上，`internal/designs/64-工具职能.md` 第四节、第七节）：组工具面时照规格写进来，技能列表每回合照快照里的工具面
    /// 找有没有 [`Role::ReadFile`]。没有的不写，以前造的快照读成没有：字节和以前一样；以前的快照一件都没写，照名字认的退路在
    /// `miyu-session` 的技能列表那一处。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// 从哪个软件包来的（施工 WK-2，`miyu_tool::Catalog::package_of`）：组工具面时照目录写进来，回合开始重筛时目录里没了的这件
    /// 照它认是不是程序升级拿掉的。不发给模型（`split` 只拿名字、说明、参数格式）。没有的不写，以前造的快照读成没有：字节
    /// 和以前一样，那些会话照以前的办法留着目录里没了的。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// 预设选中的提供者工具组。未选中的省略，旧快照不变（设计 25 W11）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lazy_group: Option<LazyGroup>,
}

impl ToolEntry {
    /// 提供者的普通工具才能合并。命令通道和有特殊职能的工具始终保留原入口（设计 25 W11）。
    pub fn can_defer(&self) -> bool {
        self.role.is_none() && !self.command_only && !self.runs_commands
    }
}

/// 执行器替工具写给模型的几句（施工 4-2）：快照里有、核心的目录里没有的工具；随包卸掉了的工具（施工 F-5 中）；工具执行时
/// 崩了。和内核替工具写的那几句放在一处（`resources/core/tool-results/`），从快照里拿，和驱动的占位一样。
#[derive(Debug, Clone)]
pub struct RunTexts {
    unavailable: Template,
    crashed: Template,
    uninstalled: Template,
}

impl RunTexts {
    /// 叫 `name` 的工具现在用不了。说法是 `core/tool-results/unavailable`（施工 4-5 上）。
    pub fn unavailable(&self, name: &str) -> Worded {
        Worded {
            text: render(&self.unavailable, name),
            said: Some(Said::new("core/tool-results/unavailable").with("name", name)),
        }
    }

    /// 叫 `name` 的工具随包卸掉了（施工 F-5 中）。说法是 `core/tool-results/uninstalled`。
    pub fn uninstalled(&self, name: &str) -> Worded {
        Worded {
            text: render(&self.uninstalled, name),
            said: Some(Said::new("core/tool-results/uninstalled").with("name", name)),
        }
    }

    /// 叫 `name` 的工具崩了。说法是 `core/tool-results/crashed`。
    pub fn crashed(&self, name: &str) -> Worded {
        Worded {
            text: render(&self.crashed, name),
            said: Some(Said::new("core/tool-results/crashed").with("name", name)),
        }
    }
}

impl Snapshot {
    /// 执行器替工具写的几句。
    ///
    /// # Errors
    ///
    /// 模板的写法坏了，或者要了 `name` 以外的字段。
    pub fn run_texts(&self) -> Result<RunTexts, BuildError> {
        let results = &self.core.tool_results;
        let texts = || -> Result<RunTexts, TemplateError> {
            Ok(RunTexts {
                unavailable: parse(&results.unavailable)?,
                crashed: parse(&results.crashed)?,
                // 以前造的快照没有这一句：照「现在用不了」说。
                uninstalled: parse(match results.uninstalled.is_empty() {
                    true => &results.unavailable,
                    false => &results.uninstalled,
                })?,
            })
        };
        texts().map_err(|error| BuildError::Texts {
            which: "executor's tool result texts",
            error,
        })
    }

    /// 带上工具面：照名字排好，交进来的先后不影响字节。
    #[must_use]
    pub fn with_tools(mut self, mut tools: Vec<ToolEntry>) -> Snapshot {
        tools.sort_by(|one, other| one.name.cmp(&other.name));
        self.lazy = lazy::Directory::build(&tools);
        self.tools = tools;
        self
    }
}

/// 工具面照发出去的先后（名字的字节序）：`session.tools` 照它列（施工 S-T）。不上工具面的不在里面；工具面读不成的是空的。
pub fn sent_names(tools: &[ToolEntry]) -> Vec<String> {
    names(tools, lazy::Directory::build(tools).as_ref())
}

impl Snapshot {
    /// 发请求时要声明的供应商侧工具名（设计 72）。
    pub fn hosted_tools(&self) -> Vec<String> {
        self.provider_search
            .as_ref()
            .map(crate::SearchPin::names)
            .unwrap_or_default()
    }

    /// 已经冻结的工具面照发出的顺序列名字，旧会话不重新决定是否合并。
    pub fn sent_names(&self) -> Vec<String> {
        let mut sent = names(&self.tools, self.lazy.as_ref());
        if let Some(index) = &self.skill_search {
            sent.push(index.entry.name.clone());
            sent.sort_unstable();
        }
        sent
    }
}

fn names(tools: &[ToolEntry], directory: Option<&lazy::Directory>) -> Vec<String> {
    let Ok((mut face, _)) = split(tools) else {
        return Vec::new();
    };
    if let Some(directory) = directory {
        directory.project(&mut face);
    }
    face.sort_by(|one, other| one.name.cmp(&other.name));
    face.into_iter().map(|spec| spec.name).collect()
}

/// 拆成组装器的工具面、内核的工具规则，照快照里的先后。
///
/// # Errors
///
/// 有两件同名的：写进 tools 数组，供应商会拒收；内核也分不清她调的是哪一件。
pub(crate) fn split(
    tools: &[ToolEntry],
) -> Result<(Vec<ToolSpec>, BTreeMap<String, ToolRule>), BuildError> {
    let mut face = Vec::with_capacity(tools.len());
    let mut rules = BTreeMap::new();
    for tool in tools {
        let rule = ToolRule {
            access: tool.access.clone(),
            parameters: tool.parameters.clone(),
            clicall: tool.clicall,
            command_only: tool.command_only,
        };
        if rules.insert(tool.name.clone(), rule).is_some() {
            return Err(BuildError::DuplicateTool(tool.name.clone()));
        }
        if tool.command_only {
            continue;
        }
        face.push(ToolSpec {
            name: tool.name.clone(),
            description: tool.description.clone(),
            parameters: tool.parameters.clone(),
        });
    }
    Ok((face, rules))
}

/// 读一份带 `name` 字段的模板，拿空的名字试换一次。
fn parse(source: &str) -> Result<Template, TemplateError> {
    let template = Template::parse(source)?;
    template.render(&BTreeMap::from([("name", "")]))?;
    Ok(template)
}

/// 换进工具名。
///
/// # Panics
///
/// 实际不会 panic：造的时候已经试换过。
fn render(template: &Template, name: &str) -> String {
    template
        .render(&BTreeMap::from([("name", name)]))
        .expect("造的时候试换过，字段都有")
}

#[cfg(test)]
mod tests;
