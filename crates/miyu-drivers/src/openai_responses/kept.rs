//! openai-responses 留着的编好的历史（施工 V-42，[`crate::Memo`]）。
//!
//! 一条消息留它写成的几项（[`input::Writer::one`]），每项单独编好。这一家的项和前后无关，照先后接上就是。system（写在
//! `instructions`）、工具面照字、照工具面原样比，一样的用留着的那一截；头尾每次照这一次的写。工具面留着的只是函数工具那一截，
//! 供应商那边的工具声明（`Call.hosted`，施工 DSR-3）每次照这一次的接在后面（`wire::write_tools`），不进留着的那一份。

use std::collections::BTreeSet;

use miyu_kernel::id::CallId;
use miyu_kernel::request::{Message, Request, ToolSpec};

use super::input::{self, Writer};
use super::{EncodeError, Encoded, FAMILY, PATH, head, rest};
use super::{discovery, wire};
use crate::fragments::piece;
use crate::memo::{Setup, Slot};
use crate::{BlobBytes, Call, DriverTexts, Fragments, Memo};

/// openai-responses 留着的。
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// 编好的每一条（几项），和 [`crate::memo::Core`] 里留着的消息一一对应。
    pub(crate) entries: Vec<Vec<Fragments>>,
    /// system 的原文和它写成的 JSON 字符串。
    system: Option<(String, Fragments)>,
    /// 工具面原样的一份和它写成的那一截（`[…]`）。
    tools: Option<(Vec<ToolSpec>, Fragments, bool)>,
    /// 是否使用原生检索，以及哪些历史调用要写成原生项。
    searches: Option<BTreeSet<CallId>>,
    /// 上一次的历史中，哪些工具结果可能受检索调用编号变化影响。
    results: BTreeSet<CallId>,
}

/// 编码（[`super::fragments_memo`]）。
pub(super) fn fragments(
    request: &Request,
    call: &Call,
    texts: &DriverTexts,
    blobs: &dyn BlobBytes,
    memo: &mut Memo,
) -> Result<Encoded<Fragments>, EncodeError> {
    let messages = &request.messages[..];
    let searches = call.discovery.as_ref().map(|_| discovery::calls(request));
    if let Slot::Responses(kept) = &memo.slot
        && match (&kept.searches, &searches) {
            (Some(before), Some(now)) => before
                .symmetric_difference(now)
                .any(|id| kept.results.contains(id)),
            (None, None) => false,
            _ => true,
        }
    {
        memo.clear();
    }
    let setup = Setup {
        family: FAMILY,
        compat: None,
        texts,
        inputs: call.inputs,
        described: &request.described,
    };
    let reused = memo.reuse(&setup, messages, call, blobs, input::provider_id);
    let Memo { core, slot } = memo;
    if !matches!(slot, Slot::Responses(_)) {
        *slot = Slot::Responses(Kept::default());
    }
    let Slot::Responses(kept) = slot else {
        unreachable!("刚放进去的就是 openai-responses 的")
    };
    kept.searches = searches;
    if kept.searches.is_some() {
        kept.results = messages
            .iter()
            .filter_map(|message| match message {
                Message::Tool { call_id, .. } => Some(*call_id),
                _ => None,
            })
            .collect();
    }
    {
        let writer = Writer::new(
            request,
            call,
            texts,
            blobs,
            core.ids(),
            kept.searches.as_ref(),
        );
        for message in &messages[reused..] {
            let mut items = Vec::new();
            writer.one(message, &mut items)?;
            kept.entries.push(items.iter().map(piece).collect());
        }
    }
    core.extend(&messages[reused..], call, blobs);
    core.settle(reused, input::provider_id);

    let mut body = head(call);
    body.reserve(
        kept.entries
            .iter()
            .flatten()
            .map(|item| item.text_len() + 1)
            .sum(),
    );
    if !request.system.is_empty() {
        if kept
            .system
            .as_ref()
            .is_none_or(|(system, _)| *system != request.system)
        {
            kept.system = Some((request.system.clone(), piece(&request.system)));
        }
        if let Some((_, system)) = &kept.system {
            body.extend_from_slice(b",\"instructions\":");
            body.append(system);
        }
    }
    body.extend_from_slice(b",\"input\":[");
    let mut ranges = Vec::new();
    for item in kept.entries.iter().flatten() {
        if !ranges.is_empty() {
            body.push(b',');
        }
        let start = body.len();
        body.append(item);
        ranges.push(start..body.len());
    }
    body.push(b']');
    if wire::listed(request, call) {
        if kept
            .tools
            .as_ref()
            .is_none_or(|(tools, _, _)| *tools != request.tools)
        {
            let functions = wire::tools(request, call.discovery.is_some());
            kept.tools = Some((
                request.tools.clone(),
                piece(&functions),
                !functions.is_empty(),
            ));
        }
        if let Some((_, tools, any_function)) = &kept.tools {
            wire::write_tools(&mut body, tools, *any_function, call);
        }
    }
    rest(&mut body, call);
    Ok(Encoded {
        body: body.finish(),
        messages: ranges,
        path: PATH.to_string(),
    })
}
