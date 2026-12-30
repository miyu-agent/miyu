//! 技能按需检索（设计 25 W12）：只用本来能列出的摘要，比较目录和一次查询需要的字节。

use miyu_kernel::raw::RawJson;
use miyu_kernel::request::ToolSpec;
use miyu_kernel::tool::{SKILL_RESULTS, SKILL_SEARCH, SkillSummary};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// 快照里固定的一件检索工具和允许查到的技能。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Directory {
    /// 给模型的工具声明。
    pub(crate) entry: ToolSpec,
    /// 只供内核查找的目录，查到才发。
    pub(crate) items: Vec<SkillSummary>,
}

impl Directory {
    /// 两次请求各扣除检索入口和提示后，净节省要能抵消最大的一页。小目录和同名冲突照旧。
    pub fn build(tools: &[crate::ToolEntry], full: &str, items: Vec<SkillSummary>) -> Option<Self> {
        if items.len() <= SKILL_RESULTS || tools.iter().any(|tool| tool.name == SKILL_SEARCH) {
            return None;
        }
        let entry = ToolSpec {
            name: SKILL_SEARCH.into(),
            description: include_str!("../../../../resources/core/skill-search.txt")
                .trim_end()
                .into(),
            parameters: RawJson::of(&json!({
                "type":"object", "properties":{"query":{"type":"string","minLength":1}},
                "required":["query"],"additionalProperties":false
            }))?,
        };
        let mut sizes = Vec::with_capacity(items.len());
        for item in &items {
            sizes.push(serde_json::to_vec(item).ok()?.len() + 1);
        }
        sizes.sort_unstable();
        let page = 1 + sizes.iter().rev().take(SKILL_RESULTS).sum::<usize>();
        let directory = Self { entry, items };
        let overhead = serde_json::to_vec(&directory.entry).ok()?.len() + directory.notice().len();
        (2 * full.len().saturating_sub(overhead) > page).then_some(directory)
    }

    /// 只给模型条数和入口，不交出名字、说明和路径。
    pub fn notice(&self) -> String {
        include_str!("../../../../resources/core/skills/search.txt")
            .trim_end()
            .replace("{count}", &self.items.len().to_string())
    }
}
