//! 按需入口的标题（施工 LL-3）。从落盘的目标拿实际工具，条目仍保留模型给的参数和名字。

use std::collections::BTreeMap;

use miyu_kernel::event::{Said, ToolTarget};
use miyu_kernel::id::CallId;

use super::Projector;
use crate::entry::{Body, EntryId, Title, Tool};
use crate::estimate;
use crate::title;
use crate::words::{self, Texts, keys};

impl Projector {
    pub(super) fn show_tool_target(&mut self, id: &EntryId, call: CallId, target: &ToolTarget) {
        self.tool_targets.insert(call, target.clone());
        let texts = self.texts.clone();
        self.touch(id, |entry| {
            if let Body::Tool(tool) = &mut entry.body {
                tool.title = tool_title(tool, Some(target), None, &BTreeMap::new(), &texts);
            }
        });
    }
}

pub(super) fn tool_title(
    tool: &Tool,
    target: Option<&ToolTarget>,
    said: Option<&Said>,
    named: &BTreeMap<String, String>,
    texts: &Texts,
) -> Title {
    let mut args = estimate::parsed(tool.standard_args.as_deref().unwrap_or(&tool.args));
    match target {
        Some(ToolTarget::Describe { names }) => Title {
            name: words::say(texts.local.as_ref(), keys::TOOL_DESCRIBE, &[])
                .unwrap_or_else(|| tool.name.clone()),
            object: (!names.is_empty()).then(|| names.join(", ")),
            said: said.and_then(|said| texts.local.say(said)),
            ..Title::default()
        },
        Some(ToolTarget::Invoke { name }) => {
            args = args["arguments_json"]
                .as_str()
                .map_or(serde_json::Value::Null, estimate::parsed);
            title::of(name, &args, tool.state, said, named, texts)
        }
        None => title::of(&tool.name, &args, tool.state, said, named, texts),
    }
}
