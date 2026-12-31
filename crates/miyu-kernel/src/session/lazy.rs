//! 插件参数和技能目录按需查询（设计 25 W11、W12）。查询只读当前快照，调用按真实工具检查和执行。

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Session;
use crate::block::ToolCall;
use crate::tool::{
    PLUGIN_BATCH, PLUGIN_DESCRIBE, PLUGIN_INVOKE, PLUGIN_SEARCH, SKILL_RESULTS, SKILL_SEARCH,
    SkillSummary, Worded,
};

mod recovery;
pub(super) mod search;

pub(super) use recovery::rediscover;

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Describe {
    Batch { names: Vec<String> },
    // 旧快照发出的仍是单件查询，返回值也要沿用原来的格式。
    Single { name: String },
}

impl Describe {
    /// 查询和时间线共用同一份读法。先限制输入项数，再按第一次出现的顺序去重。
    pub(super) fn parse(args: &str) -> Option<Self> {
        if !args.trim_start().starts_with('{') {
            return None;
        }
        let mut query: Self = serde_json::from_str(args).ok()?;
        if let Self::Batch { names } = &mut query {
            if !(1..=PLUGIN_BATCH).contains(&names.len()) {
                return None;
            }
            let mut seen = std::collections::BTreeSet::new();
            names.retain(|name| seen.insert(name.clone()));
        }
        Some(query)
    }

    pub(super) fn names(&self) -> &[String] {
        match self {
            Self::Batch { names } => names,
            Self::Single { name } => std::slice::from_ref(name),
        }
    }
}

/// 完整说明已经在目录里，批量结果只补参数。
#[derive(Serialize)]
struct Parameters<'a> {
    name: &'a str,
    parameters: &'a crate::raw::RawJson,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Invoke {
    pub(super) name: String,
    pub(super) arguments_json: String,
}

/// 查询由内核当场回答，其他两种交给原来的检查和调度。
pub(super) enum Target {
    Direct,
    Invoke(Invoke),
    Description(Worded),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    query: String,
}

/// 不搜路径。精确名字最先，然后按命中的词数、名字排，结果最多一页。
fn search(skills: &[SkillSummary], args: &str) -> Option<Worded> {
    if !args.trim_start().starts_with('{') {
        return None;
    }
    let request: Search = serde_json::from_str(args).ok()?;
    let query = request.query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    let terms: std::collections::BTreeSet<_> = query.split_whitespace().collect();
    let mut matches = Vec::new();
    for skill in skills {
        let description = skill.description.to_lowercase();
        let hits = terms
            .iter()
            .filter(|&&term| skill.name.contains(term) || description.contains(term))
            .count();
        if hits > 0 {
            matches.push((skill.name != query, std::cmp::Reverse(hits), skill));
        }
    }
    matches.sort_unstable_by_key(|(partial, hits, skill)| (*partial, *hits, skill.name.as_str()));
    let found: Vec<_> = matches
        .iter()
        .take(SKILL_RESULTS)
        .map(|item| item.2)
        .collect();
    Some(Worded {
        text: serde_json::to_string(&found).ok()?,
        said: None,
    })
}

impl Session {
    /// 只认本次实际合并的工具。外层按结构读，内层保留原文供参数修正和通知使用。
    pub(super) fn resolve_tool(&self, call: &ToolCall) -> Result<Target, Worded> {
        if call.name == SKILL_SEARCH && !self.policy.skill_search.is_empty() {
            return search(&self.policy.skill_search, &call.args)
                .map(Target::Description)
                .ok_or_else(|| self.policy.tool_texts.not_an_object(&call.name));
        }
        let directory = &self.policy.deferred;
        if directory.is_empty() {
            return Ok(Target::Direct);
        }
        let texts = &self.policy.tool_texts;
        let invalid = || texts.not_an_object(&call.name);
        match call.name.as_str() {
            PLUGIN_DESCRIBE => {
                let query = Describe::parse(&call.args).ok_or_else(invalid)?;
                let lookup = |name: &str| directory.get(name).ok_or_else(|| texts.unknown(name));
                let text = match &query {
                    Describe::Single { name } => serde_json::to_string(lookup(name)?),
                    Describe::Batch { .. } => {
                        let mut schemas = Vec::new();
                        for name in query.names() {
                            let spec = lookup(name)?;
                            schemas.push(Parameters {
                                name,
                                parameters: &spec.parameters,
                            });
                        }
                        serde_json::to_string(&schemas)
                    }
                }
                .map_err(|_| invalid())?;
                Ok(Target::Description(Worded { text, said: None }))
            }
            PLUGIN_SEARCH if !self.policy.tools.contains_key(PLUGIN_SEARCH) => {
                let found = search::lookup(directory, &call.args).ok_or_else(invalid)?;
                let text = serde_json::to_string(&found).map_err(|_| invalid())?;
                Ok(Target::Description(Worded { text, said: None }))
            }
            PLUGIN_INVOKE => {
                // serde 也会照字段顺序从数组读结构，入口只接受对象。
                if !call.args.trim_start().starts_with('{') {
                    return Err(invalid());
                }
                let invocation: Invoke = serde_json::from_str(&call.args).map_err(|_| invalid())?;
                let spec = directory
                    .get(&invocation.name)
                    .ok_or_else(|| texts.unknown(&invocation.name))?;
                self.validate_deferred_args(spec, &invocation.arguments_json)?;
                Ok(Target::Invoke(invocation))
            }
            name if directory.contains_key(name) => {
                let spec = &directory[name];
                if !search::previously_returned(&self.history, call, spec) {
                    return Err(texts.unknown(name));
                }
                self.validate_deferred_args(spec, &call.args)?;
                Ok(Target::Direct)
            }
            _ => Ok(Target::Direct),
        }
    }

    /// 先查原始参数对象和顶层必填项，再走原有的参数修正和权限链。
    fn validate_deferred_args(
        &self,
        spec: &crate::request::ToolSpec,
        args: &str,
    ) -> Result<(), Worded> {
        let invalid = || self.policy.tool_texts.not_an_object(&spec.name);
        let object: serde_json::Map<String, Value> =
            serde_json::from_str(args).map_err(|_| invalid())?;
        let schema: Value = serde_json::from_str(spec.parameters.get()).map_err(|_| invalid())?;
        if schema["required"].as_array().is_some_and(|keys| {
            keys.iter()
                .filter_map(Value::as_str)
                .any(|key| !object.contains_key(key))
        }) {
            return Err(Worded {
                text: spec.parameters.get().into(),
                said: None,
            });
        }
        Ok(())
    }

    /// 通知使用实际名字和修正前的参数。查询和被入口拦下的调用不通知（设计 25 W11）。
    pub fn tool_for_after<'a>(&self, call: &'a ToolCall) -> Option<(Cow<'a, str>, Cow<'a, str>)> {
        if (!self.policy.deferred.is_empty()
            && (call.name == PLUGIN_DESCRIBE
                || (call.name == PLUGIN_SEARCH && !self.policy.tools.contains_key(PLUGIN_SEARCH))))
            || (!self.policy.skill_search.is_empty() && call.name == SKILL_SEARCH)
        {
            return None;
        }
        match self.resolve_tool(call).ok()? {
            Target::Direct => Some((Cow::Borrowed(&call.name), Cow::Borrowed(&call.args))),
            Target::Invoke(inner) => {
                Some((Cow::Owned(inner.name), Cow::Owned(inner.arguments_json)))
            }
            Target::Description(_) => None,
        }
    }
}
