//! 预设选中的工具组共用两个固定入口（设计 25 W11）。只在组工具面时决定，回放照快照。

use std::collections::{BTreeMap, BTreeSet};

use miyu_kernel::tool::{PLUGIN_BATCH, PLUGIN_DESCRIBE, PLUGIN_INVOKE};
use serde_json::json;

use super::{LazyGroup, RawJson, ToolEntry, ToolSpec, split};
use serde::{Deserialize, Serialize};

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
        for tool in tools {
            if matches!(tool.name.as_str(), PLUGIN_DESCRIBE | PLUGIN_INVOKE) {
                return None;
            }
            match &tool.lazy_group {
                Some(LazyGroup::Group(group)) => *counts.entry(group).or_insert(0) += 1,
                Some(LazyGroup::Individual {}) => {
                    individual.insert(tool.name.clone());
                }
                None => {}
            }
        }
        let groups = counts.values().any(|&count| count > 2);
        if !groups && individual.is_empty() {
            return None;
        }
        let (mut face, _) = split(tools).ok()?;
        face.sort_by(|a, b| a.name.cmp(&b.name));
        let fixed = if individual.is_empty() {
            None
        } else {
            Some(Self::new(&face, individual)?)
        };
        if !groups {
            return fixed;
        }

        // 单件指定的节省在两边都有，不能让大工具替不划算的组抵消开销。
        let mut names = BTreeSet::new();
        for tool in tools {
            if let Some(LazyGroup::Group(group)) = &tool.lazy_group
                && counts[group] > 2
            {
                names.insert(tool.name.clone());
            }
        }
        let mut largest = 0;
        for spec in face.iter().filter(|spec| names.contains(&spec.name)) {
            largest = largest.max(serde_json::to_vec(spec).ok()?.len());
        }
        if let Some(directory) = &fixed {
            names.extend(directory.names.iter().cloned());
        }
        let directory = Self::new(&face, names)?;
        let full = Self::bytes(&face, fixed.as_ref())?;
        let folded = Self::bytes(&face, Some(&directory))?;
        if 2 * full.saturating_sub(folded) > folded + largest {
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
        let mut description = include_str!("../../../../resources/core/plugin-describe.txt")
            .trim_end()
            .to_string();
        for spec in face.iter().filter(|spec| names.contains(&spec.name)) {
            description.push('\n');
            description.push_str(&spec.name);
            if !spec.description.is_empty() {
                description.push(' ');
                description.push_str(&spec.description);
            }
        }
        let describe = ToolSpec {
            name: PLUGIN_DESCRIBE.into(),
            description,
            parameters: RawJson::of(&json!({
                "type":"object","properties":{"names":{
                    "type":"array","items":{"type":"string"},"minItems":1,"maxItems":PLUGIN_BATCH
                }},
                "required":["names"],"additionalProperties":false
            }))?,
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
