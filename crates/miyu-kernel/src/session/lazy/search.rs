//! 按名字、用途检索按需工具，并核对原名调用的有效历史（设计 25 W13）。

use std::collections::{BTreeMap, BTreeSet};

use super::Search;
use crate::block::{Block, ToolCall};
use crate::event::{Body, ToolStatus, ToolTarget};
use crate::history::History;
use crate::origin::By;
use crate::request::ToolSpec;
use crate::tool::{PLUGIN_BATCH, PLUGIN_SEARCH};

/// 限制一次查询和一件工具的分词量。返回的声明仍给完整原文。
const QUERY_BYTES: usize = 256;
const QUERY_TERMS: usize = 32;
const DOCUMENT_CHARS: usize = 16_384;
/// BM25 的词频饱和与文档长度校正，采用常用默认值。
const K1: f64 = 1.2;
const B: f64 = 0.75;

/// 英文把连续的字母和数字当作词，中日韩补单字和相邻两字，支持无空格的工具说明。
fn tokens(text: &str, mut push: impl FnMut(&str)) {
    let mut word = String::new();
    let mut previous = None;
    for ch in text
        .chars()
        .take(DOCUMENT_CHARS)
        .flat_map(char::to_lowercase)
    {
        if cjk(ch) {
            if !word.is_empty() {
                push(&word);
                word.clear();
            }
            if let Some(before) = previous {
                word.push(before);
                word.push(ch);
                push(&word);
                word.clear();
            }
            word.push(ch);
            push(&word);
            word.clear();
            previous = Some(ch);
        } else {
            previous = None;
            if ch.is_alphanumeric() {
                word.push(ch);
            } else if !word.is_empty() {
                push(&word);
                word.clear();
            }
        }
    }
    if !word.is_empty() {
        push(&word);
    }
}

fn cjk(ch: char) -> bool {
    matches!(ch, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{20000}'..='\u{323af}')
}

struct Document<'a> {
    spec: &'a ToolSpec,
    counts: Vec<u32>,
    length: u32,
}

impl<'a> Document<'a> {
    fn of(spec: &'a ToolSpec, terms: &BTreeMap<String, usize>) -> Self {
        let mut counts = vec![0; terms.len()];
        let mut length = 0;
        for text in [&spec.name, &spec.description] {
            tokens(text, |term| {
                length += 1;
                if let Some(&i) = terms.get(term) {
                    counts[i] += 1;
                }
            });
        }
        Self {
            spec,
            counts,
            length,
        }
    }

    fn score(&self, weights: &[f64], average: f64) -> f64 {
        let scale = K1 * (1.0 - B + B * f64::from(self.length) / average);
        self.counts
            .iter()
            .zip(weights)
            .map(|(&count, weight)| {
                let count = f64::from(count);
                weight * count * (K1 + 1.0) / (count + scale)
            })
            .sum()
    }
}

/// 精确完整名排在最前。其他命中按 BM25 降序、名字升序排。
pub(in crate::session) fn lookup<'a>(
    directory: &'a BTreeMap<String, ToolSpec>,
    args: &str,
) -> Option<Vec<&'a ToolSpec>> {
    if !args.trim_start().starts_with('{') {
        return None;
    }
    let search: Search = serde_json::from_str(args).ok()?;
    let query = search.query.trim();
    if query.is_empty() || query.len() > QUERY_BYTES {
        return None;
    }
    // 确切知道名字时一次取齐，避免共享前缀的其他工具挤掉目标。
    let names: Vec<_> = query.split(',').map(str::trim).collect();
    if names.iter().all(|name| directory.contains_key(*name)) {
        if names.len() > PLUGIN_BATCH {
            return None;
        }
        let mut seen = BTreeSet::new();
        return Some(
            names
                .into_iter()
                .filter(|name| seen.insert(*name))
                .map(|name| &directory[name])
                .collect(),
        );
    }
    let mut words = BTreeSet::new();
    tokens(query, |term| {
        if words.len() < QUERY_TERMS {
            words.insert(term.to_owned());
        }
    });
    if words.is_empty() {
        return Some(Vec::new());
    }
    let terms: BTreeMap<_, _> = words.into_iter().zip(0..).collect();
    let documents: Vec<_> = directory
        .values()
        .map(|spec| Document::of(spec, &terms))
        .collect();
    let mut total = 0.0;
    let mut number = 0.0;
    let mut frequencies = vec![0.0; terms.len()];
    for document in &documents {
        total += f64::from(document.length);
        number += 1.0;
        for (&count, frequency) in document.counts.iter().zip(&mut frequencies) {
            if count > 0 {
                *frequency += 1.0;
            }
        }
    }
    let average = (total / number).max(1.0);
    let weights: Vec<_> = frequencies
        .into_iter()
        .map(|freq| (1.0_f64 + (number - freq + 0.5) / (freq + 0.5)).ln())
        .collect();
    let mut ranked = Vec::new();
    for doc in documents {
        let exact = doc.spec.name.eq_ignore_ascii_case(query);
        let score = doc.score(&weights, average);
        if exact || score > 0.0 {
            ranked.push((!exact, score, doc.spec));
        }
    }
    ranked.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.total_cmp(&a.1))
            .then_with(|| a.2.name.cmp(&b.2.name))
    });
    Some(
        ranked
            .into_iter()
            .take(PLUGIN_BATCH)
            .map(|(_, _, spec)| spec)
            .collect(),
    )
}

/// 只从已进入模型历史的内核结果取声明，同一步并行发出的查询不能给原名调用授权。
pub(super) fn previously_returned(history: &History, call: &ToolCall, spec: &ToolSpec) -> bool {
    let events = history.events();
    events.iter().rev().any(|event| {
        if event.seq >= call.call_id.message() || event.by != By::Kernel {
            return false;
        }
        let Body::ToolResult(result) = &event.body else {
            return false;
        };
        if result.status != ToolStatus::Ok || result.call_id.message() >= event.seq {
            return false;
        }
        let Ok(message) = events.binary_search_by_key(&result.call_id.message(), |event| event.seq) else {
            return false;
        };
        let Body::MessageAssistant(reply) = &events[message].body else {
            return false;
        };
        if !matches!(events[message].by, By::Model(_))
            || !matches!(reply.tool_targets.get(&result.call_id), Some(ToolTarget::Describe { names }) if names.contains(&spec.name))
            || !reply.blocks.iter().any(|block| matches!(block, Block::ToolCall(query)
                if query.call_id == result.call_id && query.name == PLUGIN_SEARCH))
        {
            return false;
        }
        let [Block::Text(text)] = result.blocks.as_slice() else {
            return false;
        };
        serde_json::from_str::<Vec<ToolSpec>>(&text.text)
            .is_ok_and(|specs| specs.contains(spec))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::RawJson;

    #[test]
    fn exact_names_first_and_relevant_descriptions_rank_by_bm25() {
        let mut directory: BTreeMap<_, _> = [
            ("zip", "Crunch statistics"),
            ("stats", "Archive archive archive"),
            ("report", "Calculate statistics"),
        ]
        .into_iter()
        .map(|(name, description)| {
            (
                name.into(),
                ToolSpec {
                    name: name.into(),
                    description: description.into(),
                    parameters: RawJson::of(&serde_json::json!({"type":"object"})).unwrap(),
                },
            )
        })
        .collect();
        for i in 0..12 {
            let name = format!("routine-{i:02}");
            directory.insert(
                name.clone(),
                ToolSpec {
                    name,
                    description: "Statistics".into(),
                    parameters: RawJson::of(&serde_json::json!({"type":"object"})).unwrap(),
                },
            );
        }
        let names = |args| {
            lookup(&directory, args)
                .unwrap()
                .into_iter()
                .map(|spec| spec.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(r#"{"query":" ZIP "}"#), ["zip"]);
        assert_eq!(names(r#"{"query":"archive statistics"}"#)[0], "stats");
        assert_eq!(
            names(r#"{"query":"statistics"}"#),
            [
                "report",
                "routine-00",
                "routine-01",
                "routine-02",
                "routine-03",
                "routine-04",
                "routine-05",
                "routine-06"
            ]
        );
    }
}
