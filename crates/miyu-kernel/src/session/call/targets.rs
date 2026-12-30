//! 按需工具的显示目标（施工 LL-3）。在内核按策略确认入口，只把目标名字单独记给投影。

use std::collections::BTreeMap;

use crate::block::ToolCall;
use crate::event::ToolTarget;
use crate::id::CallId;
use crate::session::Session;
use crate::session::lazy::{Describe, Target};
use crate::tool::{PLUGIN_DESCRIBE, PLUGIN_INVOKE};

impl Session {
    pub(super) fn tool_targets(&self, calls: &[ToolCall]) -> BTreeMap<CallId, ToolTarget> {
        if self.policy.deferred.is_empty() {
            return BTreeMap::new();
        }
        calls
            .iter()
            .filter_map(|call| {
                let target = match call.name.as_str() {
                    PLUGIN_DESCRIBE => {
                        let requested = Describe::parse(&call.args)?;
                        let names = requested
                            .names()
                            .iter()
                            .filter(|name| self.policy.deferred.contains_key(*name))
                            .cloned()
                            .collect();
                        ToolTarget::Describe { names }
                    }
                    PLUGIN_INVOKE => match self.resolve_tool(call).ok()? {
                        Target::Invoke(inner) => ToolTarget::Invoke { name: inner.name },
                        _ => return None,
                    },
                    _ => return None,
                };
                Some((call.call_id, target))
            })
            .collect()
    }
}
