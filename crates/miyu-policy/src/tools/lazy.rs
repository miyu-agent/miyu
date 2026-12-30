//! 预设选中的工具组共用两个固定入口（设计 25 W11）。只在组工具面时决定，回放照快照。

use std::collections::{BTreeMap, BTreeSet};

use miyu_kernel::tool::{PLUGIN_DESCRIBE, PLUGIN_INVOKE};
use serde_json::json;

use super::{RawJson, ToolEntry, ToolSpec, split};
use serde::{Deserialize, Serialize};

/// 只有实际折叠的工具才在这里。完整说明和规则仍在原工具面。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Directory {
    names: BTreeSet<String>,
    entries: [ToolSpec; 2],
}

impl Directory {
    /// 在两次请求的节省足够再发一次工具面和一份查询结果时才合并。
    pub(super) fn build(tools: &[ToolEntry]) -> Option<Self> {
        let mut counts = BTreeMap::new();
        for tool in tools {
            if matches!(tool.name.as_str(), PLUGIN_DESCRIBE | PLUGIN_INVOKE) {
                return None;
            }
            if let Some(group) = &tool.lazy_group {
                *counts.entry(group).or_insert(0) += 1;
            }
        }
        if !counts.values().any(|&count| count > 2) {
            return None;
        }
        let names: BTreeSet<_> = tools
            .iter()
            .filter(|tool| {
                tool.lazy_group
                    .as_ref()
                    .is_some_and(|group| counts[group] > 2)
            })
            .map(|tool| tool.name.clone())
            .collect();
        let (mut face, _) = split(tools).ok()?;
        face.sort_by(|a, b| a.name.cmp(&b.name));
        let full = serde_json::to_vec(&face).ok()?.len();
        let mut largest = 0;
        let mut description = include_str!("../../../../resources/core/plugin-describe.txt")
            .trim_end()
            .to_string();
        for spec in face.iter().filter(|spec| names.contains(&spec.name)) {
            largest = largest.max(serde_json::to_vec(spec).ok()?.len());
            description.push('\n');
            description.push_str(&spec.name);
            if let Some(line) = spec.description.trim().lines().next() {
                description.push(' ');
                description.extend(line.chars().take(80));
            }
        }
        let describe = ToolSpec {
            name: PLUGIN_DESCRIBE.into(),
            description,
            parameters: RawJson::of(&json!({
                "type":"object","properties":{"name":{"type":"string"}},
                "required":["name"],"additionalProperties":false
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
        let directory = Self {
            names,
            entries: [describe, invoke],
        };
        directory.project(&mut face);
        let folded = serde_json::to_vec(&face).ok()?.len();
        (2 * full.saturating_sub(folded) > folded + largest).then_some(directory)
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
