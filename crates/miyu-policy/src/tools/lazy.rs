//! 预设选中的工具组共用两个固定入口（设计 25 W11、W12）。只在组工具面时决定，回放照快照。

use std::collections::{BTreeMap, BTreeSet};

use miyu_kernel::tool::{PLUGIN_BATCH, PLUGIN_DESCRIBE, PLUGIN_INVOKE, PLUGIN_SEARCH};
use serde_json::{Value, json};

use super::{LazyGroup, RawJson, Snapshot, ToolEntry, ToolSpec, split};
use serde::{Deserialize, Serialize};

/// 达到八批时试用按意图检索（设计 25 W13）。
const SEARCH_THRESHOLD: usize = PLUGIN_BATCH * 8;

/// 只有实际折叠的工具才在这里。完整说明和规则仍在原工具面。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Directory {
    names: BTreeSet<String>,
    entries: [ToolSpec; 2],
}

impl Directory {
    /// 逐件指定的始终按需。组和自动选择的还要检查折叠后能否抵消一次额外查询。
    pub(super) fn build(tools: &[ToolEntry]) -> Option<Self> {
        let mut counts = BTreeMap::new();
        let mut individual = BTreeSet::new();
        let mut automatic = BTreeSet::new();
        for tool in tools {
            if matches!(
                tool.name.as_str(),
                PLUGIN_DESCRIBE | PLUGIN_INVOKE | PLUGIN_SEARCH
            ) {
                return None;
            }
            match &tool.lazy_group {
                Some(LazyGroup::Group(group)) => *counts.entry(group).or_insert(0) += 1,
                Some(LazyGroup::Automatic { .. }) => {
                    automatic.insert(tool.name.clone());
                }
                Some(LazyGroup::Individual {}) => {
                    individual.insert(tool.name.clone());
                }
                None => {}
            }
        }
        let groups: BTreeSet<_> = tools
            .iter()
            .filter_map(|tool| match &tool.lazy_group {
                Some(LazyGroup::Group(group)) if counts[group] > 2 => Some(tool.name.clone()),
                _ => None,
            })
            .collect();
        if individual.is_empty() && groups.is_empty() && automatic.len() < 3 {
            return None;
        }
        let (mut face, _) = split(tools).ok()?;
        face.sort_by(|a, b| a.name.cmp(&b.name));
        let mut selected = if individual.is_empty() {
            None
        } else {
            Some(Self::new(&face, individual)?)
        };
        // 手动组按请求和工具结果两次算。自动候选已排除常用工具，再计一次后续请求。
        for (names, requests) in [(groups, 2), (automatic, 3)] {
            if names.len() >= 3 {
                selected = Self::consider(&face, selected, names, requests);
            }
        }
        selected
    }

    /// 只比较这次加入的候选，逐件指定和前一步已经节省的字节不能重复计算。
    fn consider(
        face: &[ToolSpec],
        fixed: Option<Self>,
        mut names: BTreeSet<String>,
        requests: usize,
    ) -> Option<Self> {
        let mut largest = 0;
        for spec in face.iter().filter(|spec| names.contains(&spec.name)) {
            largest = largest.max(serde_json::to_vec(spec).ok()?.len());
        }
        if let Some(directory) = &fixed {
            names.extend(directory.names.iter().cloned());
        }
        let directory = Self::new(face, names)?;
        let full = Self::bytes(face, fixed.as_ref())?;
        let folded = Self::bytes(face, Some(&directory))?;
        if requests * full.saturating_sub(folded) > folded + largest {
            Some(directory)
        } else {
            fixed
        }
    }

    /// 只为比较大小，借用原声明，避免再复制一份参数格式。
    fn bytes(face: &[ToolSpec], directory: Option<&Self>) -> Option<usize> {
        let Some(directory) = directory else {
            return Some(serde_json::to_vec(face).ok()?.len());
        };
        let projected: Vec<_> = face
            .iter()
            .filter(|spec| !directory.names.contains(&spec.name))
            .chain(&directory.entries)
            .collect();
        Some(serde_json::to_vec(&projected).ok()?.len())
    }

    fn new(face: &[ToolSpec], names: BTreeSet<String>) -> Option<Self> {
        let describe = if names.len() >= SEARCH_THRESHOLD {
            search_entry()?
        } else {
            Self::listing(face, &names)?
        };
        let invoke = ToolSpec {
            name: PLUGIN_INVOKE.into(),
            description: include_str!("../../../../resources/core/plugin-invoke.txt")
                .trim_end()
                .into(),
            parameters: RawJson::of(&json!({
                "type":"object","properties":{"name":{"type":"string"},"arguments_json":{"type":"string"}},
                "required":["name","arguments_json"],"additionalProperties":false
            }))?,
        };
        Some(Self {
            names,
            entries: [describe, invoke],
        })
    }

    fn listing(face: &[ToolSpec], names: &BTreeSet<String>) -> Option<ToolSpec> {
        let mut description = include_str!("../../../../resources/core/plugin-describe.txt")
            .trim_end()
            .to_string();
        for spec in face.iter().filter(|spec| names.contains(&spec.name)) {
            description.push('\n');
            description.push_str(&spec.name);
            if let Some(name) = single_string_argument(&spec.parameters) {
                description.push('(');
                description.push_str(&name);
                description.push(')');
            }
            if !spec.description.is_empty() {
                description.push(' ');
                description.push_str(&spec.description);
            }
        }
        Some(ToolSpec {
            name: PLUGIN_DESCRIBE.into(),
            description,
            parameters: RawJson::of(&json!({
                "type":"object","properties":{"names":{
                    "type":"array","items":{"type":"string"},"minItems":1,"maxItems":PLUGIN_BATCH
                }},
                "required":["names"],"additionalProperties":false
            }))?,
        })
    }

    /// 从发给模型的声明里取出目录中的工具，交给内核。权限规则不动。
    pub(crate) fn project(&self, face: &mut Vec<ToolSpec>) -> BTreeMap<String, ToolSpec> {
        let deferred = face
            .extract_if(.., |spec| self.names.contains(&spec.name))
            .map(|spec| (spec.name.clone(), spec))
            .collect();
        face.extend(self.entries.iter().cloned());
        deferred
    }
}

/// 只提示能直接构造的单字段对象，遇到额外约束仍需要查原声明。
fn single_string_argument(parameters: &RawJson) -> Option<String> {
    let schema: Value = serde_json::from_str(parameters.get()).ok()?;
    let object = schema.as_object()?;
    if schema["type"] != "object"
        || !object.keys().all(|key| {
            matches!(
                key.as_str(),
                "type"
                    | "properties"
                    | "required"
                    | "additionalProperties"
                    | "description"
                    | "title"
            )
        })
        || object
            .get("additionalProperties")
            .is_some_and(|value| !value.is_boolean())
    {
        return None;
    }
    let [name] = schema["required"].as_array()?.as_slice() else {
        return None;
    };
    let name = name.as_str()?;
    let properties = schema["properties"].as_object()?;
    let argument = properties.get(name)?.as_object()?;
    if properties.len() != 1
        || !argument.get("type").is_some_and(|value| value == "string")
        || !argument
            .keys()
            .all(|key| matches!(key.as_str(), "type" | "description" | "title"))
        || !miyu_kernel::tool::brief_argument(name)
    {
        return None;
    }
    Some(name.into())
}

/// 两种协议和兼容入口共用查询参数。说明没有目录内容。
fn search_entry() -> Option<ToolSpec> {
    Some(ToolSpec {
        name: PLUGIN_SEARCH.into(),
        description: include_str!("../../../../resources/core/plugin-search.txt")
            .trim_end()
            .into(),
        parameters: RawJson::of(&json!({
            "type":"object","properties":{"query":{"type":"string"}},
            "required":["query"],"additionalProperties":false
        }))?,
    })
}

impl Snapshot {
    /// 只有快照选中的可见工具能交给原生检索。旧快照里有同名工具的也不替换。
    pub fn discovery(&self) -> Option<miyu_drivers::Discovery> {
        let directory = self.lazy.as_ref()?;
        if self.tools.iter().any(|tool| tool.name == PLUGIN_SEARCH) {
            return None;
        }
        let tools: Vec<_> = self
            .tools
            .iter()
            .filter(|tool| !tool.command_only && directory.names.contains(&tool.name))
            .map(|tool| ToolSpec {
                name: tool.name.clone(),
                description: tool.description.clone(),
                parameters: tool.parameters.clone(),
            })
            .collect();
        (!tools.is_empty()).then_some(miyu_drivers::Discovery {
            entry: search_entry()?,
            tools,
        })
    }
}
