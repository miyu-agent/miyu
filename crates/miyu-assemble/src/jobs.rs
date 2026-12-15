//! 两种回报渲染成一块带标签的事实（施工 7-2，`internal/blueprint/kernel/request.md`「回报」，`agents.md` 第九条）；子代理发来的
//! 留言也包一层标签，注明是哪个子代理（施工 7-7）。
//!
//! 标签带任务编号、标题、结束的原因，里面一行一句。标题照有效历史记着的派出去过的任务取（[`History::dispatched`]）：
//! 派它的那一条压缩掉了也在。派它的那一轮撤掉了的不渲染：派它的调用已经不在上下文里了（`agents.md` 第七条第 2 条）。
//!
//! 后台命令结束写结束了、退出码或者信号、用时、输出有多少字和怎么看；回报带着输出的最后一段的（施工 7-13，最多 2000
//! 个字），直接带上它，整份的只写一句开头，截过的说一共多少字、全文怎么看。子代理的回报带正文。输出、正文都原样放、不
//! 转义：和检查点里的摘要一样，是多行正文；只中和提前写出的本标签收尾（施工 AS-10，`tag::defuse`）。
//!
//! 人停的（`stopped`、不带 `by_model`：`job.stop`、删子会话），两种都在标签那一行后面先写一句是人停的（施工 7-2
//! 补）：人停的叫醒她，不写她会当成任务自己停了。她自己用 `jobs` 停的不写：不叫醒她，停它的那次调用就在上下文里。以前
//! 造的快照里没有这一句，是空的，照原来的写。
//!
//! 子代理的回报记着那一刻别的子代理里还有谁在跑的（施工 SA-1，#91），收尾标签后面接一句还有谁、或者没有别的在跑：她不用
//! 自己数派了几个、回来几份。记下就不变，每次请求照原样渲染。

use std::collections::BTreeMap;

use miyu_kernel::block::Block;
use miyu_kernel::event::{Body, ChildReason, ChildReported, JobLines, JobReason, JobReported};
use miyu_kernel::history::{Dispatched, History};
use miyu_kernel::id::{JobId, Seq};
use miyu_kernel::origin::By;
use miyu_kernel::template::Template;

use crate::tag::{defuse, tagged};
use crate::texts::JobTexts;

/// 回报那一块，照种类：后台命令结束、子代理的回报、监视的命令出的行（施工 MN-1 上）；别的种类没有。
pub(crate) fn report(history: &History, body: &Body, texts: &JobTexts) -> Option<String> {
    match body {
        Body::JobReported(reported) => command(history, reported, texts),
        Body::ChildReported(reported) => subagent(history, reported, texts),
        Body::JobLines(seen) => lines(history, seen, texts),
        _ => None,
    }
}

/// 后台命令结束的那一块：人停的先写一句，再是退出码或者信号、用时、输出；派它的那一轮撤掉了、没派过的，没有。
pub(crate) fn command(
    history: &History,
    reported: &JobReported,
    texts: &JobTexts,
) -> Option<String> {
    let dispatched = shown(history, &reported.job)?;
    let mut block = open(
        &texts.command_open,
        &reported.job,
        dispatched,
        reported.reason.as_str(),
    );
    if reported.reason == JobReason::Stopped && !reported.by_model {
        block.push_str(&texts.stopped_by_user);
    }
    // 输出没存下来的，字数也不写：她读不到。
    let chars = reported.chars.filter(|_| reported.output.is_some());
    // 带着最后一段的（施工 7-13）：直接带上，不再写「有多少字、怎么看」那一句；以前的快照没有那两份字的照旧。
    let tail = reported
        .tail
        .as_deref()
        .zip(chars)
        .filter(|_| !texts.command_tail.is_empty());
    let lines = [
        (
            &texts.command_exit,
            "code",
            reported.exit_code.map(|n| n.to_string()),
        ),
        (
            &texts.command_signal,
            "signal",
            reported.signal.map(|n| n.to_string()),
        ),
        (
            &texts.command_duration,
            "ms",
            reported.duration_ms.map(|n| n.to_string()),
        ),
        (
            &texts.command_output,
            "chars",
            chars.filter(|_| tail.is_none()).map(|n| n.to_string()),
        ),
    ];
    for (template, field, value) in lines {
        if let Some(value) = value {
            block.push_str(&fill(template, &[(field, &value)]));
        }
    }
    if let Some((tail, chars)) = tail {
        let shown = tail.chars().count() as u64;
        match shown == chars {
            true => block.push_str(&texts.command_tail),
            false => block.push_str(&fill(
                &texts.command_tail_cut,
                &[("shown", &shown.to_string()), ("chars", &chars.to_string())],
            )),
        }
        block.push_str(&defuse(tail, &[&texts.command_close]));
        if !tail.ends_with('\n') {
            block.push('\n');
        }
    }
    block.push_str(&texts.command_close);
    Some(block)
}

/// 监视的命令出的一批行那一块（施工 MN-1 上，设计 56 第四节第 2 条）：标签带编号、标题，中间原样放这一批（截过的中间已经
/// 有一行省了多少），只中和提前写出的本标签收尾。派它的那一轮撤掉了、没派过的，以前造的快照没有这两份字的，没有。
pub(crate) fn lines(history: &History, seen: &JobLines, texts: &JobTexts) -> Option<String> {
    if texts.lines_close.is_empty() {
        return None;
    }
    let dispatched = shown(history, &seen.job)?;
    let job = seen.job.to_string();
    let mut block = fill(
        &texts.lines_open,
        &[("job", &job), ("title", &dispatched.title)],
    );
    block.push_str(&defuse(&seen.text, &[&texts.lines_close]));
    if !seen.text.ends_with('\n') {
        block.push('\n');
    }
    block.push_str(&texts.lines_close);
    Some(block)
}

/// 子代理的回报那一块：人停的、人插过话的、截过的各注明一句，接着是正文；一个字都没说的，写它没说话就结束了。派它的
/// 那一轮撤掉了、没派过的，没有。
pub(crate) fn subagent(
    history: &History,
    reported: &ChildReported,
    texts: &JobTexts,
) -> Option<String> {
    let dispatched = shown(history, &reported.job)?;
    let mut block = open(
        &texts.subagent_open,
        &reported.job,
        dispatched,
        reported.reason.as_str(),
    );
    if reported.reason == ChildReason::Stopped && !reported.by_model {
        block.push_str(&texts.stopped_by_user);
    }
    if reported.person {
        block.push_str(&texts.subagent_person);
    }
    if reported.truncated {
        block.push_str(&texts.subagent_truncated);
    }
    match reported.text.is_empty() {
        true => block.push_str(&texts.subagent_silent),
        false => {
            block.push_str(&defuse(&reported.text, &[&texts.subagent_close]));
            if !reported.text.ends_with('\n') {
                block.push('\n');
            }
        }
    }
    block.push_str(&texts.subagent_close);
    if let Some(running) = &reported.running {
        block.push_str(&others(history, running, texts));
    }
    Some(block)
}

/// 回报那一块末尾、收尾标签后面那一句（施工 SA-1，#91，`kernel/request.md`「回报」第 4 条）：父会话记下这份回报的那一刻
/// 别的子代理里还有谁在跑，一个一个写编号和标题，逗号接起来；一个都没有的写没有别的在跑。写在收尾标签外面：子代理的正文
/// 只中和了收尾标签，伪造不了它。以前造的快照没有那几份字的，那几份是空的，换出来也是空的（那种会话内核本来也不记）。
fn others(history: &History, running: &[JobId], texts: &JobTexts) -> String {
    if running.is_empty() {
        return texts.subagent_none_running.clone();
    }
    let jobs: Vec<String> = running
        .iter()
        .map(|job| {
            let title = history
                .dispatched(job)
                .map_or("", |dispatched| dispatched.title.as_str());
            fill(
                &texts.subagent_running_job,
                &[("job", &job.to_string()), ("title", title)],
            )
        })
        .collect();
    // 每一个已经照模板转义过，接起来再换进去就不再转义：再转一遍，标题外面的引号也会被写成 `\u0022`。
    let jobs = jobs.join(", ");
    texts
        .subagent_running
        .fill(&BTreeMap::from([("jobs", jobs.as_str())]), str::to_string)
        .unwrap_or_default()
}

/// 人这边的一条消息的块（施工 7-7，`internal/blueprint/kernel/request.md`「子代理的留言」）：发消息的是这个会话派的子代理
/// （`by` 是它的子会话）的，包一层标签，注明是哪个子代理（编号、标题），它的话原样放、不转义，末尾没有换行的补一个；
/// 字以外的块接在后面。派它的那一轮撤掉了的，一块都不出：派它的调用已经不在上下文里了，和它的回报一样。子会话里人直接说的
/// 话也包一层标签（施工 PM-1）：子会话的场所说明讲明交代是父会话写的，人切进来说的话不包就分不出来。别人发的（主会话里人
/// 说的、父会话发给子代理的交代和留言）原样交回。以前造的快照没有标签，标签是空的，只剩它的话。
pub(crate) fn message(
    history: &History,
    (seq, by): (Seq, &By),
    blocks: Vec<Block>,
    texts: Option<&JobTexts>,
) -> Vec<Block> {
    if let (By::Person(_), Some(texts)) = (by, texts)
        && history.childs_own(seq)
        && !texts.user_message_open.is_empty()
    {
        let open = texts.user_message_open.clone();
        return tagged(open, blocks, &texts.user_message_close);
    }
    let (By::Session(session), Some(texts)) = (by, texts) else {
        return blocks;
    };
    let Some((job, dispatched)) = history.subagent(&session.id) else {
        return blocks;
    };
    if dispatched.undone {
        return Vec::new();
    }
    let job = job.to_string();
    let open = &texts.subagent_message_open;
    let open = fill(open, &[("job", &job), ("title", &dispatched.title)]);
    tagged(open, blocks, &texts.subagent_message_close)
}

/// 派出去过、派它的那一轮还在的任务。
fn shown<'h>(history: &'h History, job: &JobId) -> Option<&'h Dispatched> {
    history
        .dispatched(job)
        .filter(|dispatched| !dispatched.undone)
}

/// 标签那一行：编号、标题、原因，字段照模板的规矩转义。
fn open(template: &Template, job: &JobId, dispatched: &Dispatched, reason: &str) -> String {
    let job = job.to_string();
    fill(
        template,
        &[
            ("job", &job),
            ("title", &dispatched.title),
            ("reason", reason),
        ],
    )
}

/// 换字段。造快照时试换过，这里换不出只会是造的时候没查到的 bug，照空的写。
pub(crate) fn fill(template: &Template, fields: &[(&str, &str)]) -> String {
    let fields: BTreeMap<&str, &str> = fields.iter().copied().collect();
    template.render(&fields).unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests;
