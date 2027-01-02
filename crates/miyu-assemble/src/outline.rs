//! 混合压缩的清单（施工 CT-5，`internal/blueprint/compaction.md` 第十六条，照 LiteMiyu 御剑版）：替代掉的几轮里，人的话、她的
//! 回答留原文，工具调用一次一行标题（她问、人答了的，回答是人的话，也留原文），思考、工具的输出、注入的事实不要。
//!
//! 一条一段，头一行是 `#<第几条> <谁>`，工具是 `#<第几条> <工具名>: <标题>`，序号就是日志里的，`history` 照它读得回来。人的一句话、
//! 一份回报太长的只留头尾；群里旁听的挨着的几行合成一段。
//!
//! 只在压缩那一刻写一次，写好的字记进检查点，以后照原样回放：这里的写法以后改了，发过的请求也不变。

use miyu_kernel::assemble::Listed;
use miyu_kernel::block::Block;
use miyu_kernel::estimate::BYTES_PER_TOKEN;
use miyu_kernel::event::{Body, EndReason, Event, ToolResult, ToolStatus, ToolTarget};
use miyu_kernel::history::History;
use miyu_kernel::id::{CallId, Seq};
use std::collections::{BTreeMap, BTreeSet};

use crate::recap::excerpt;
use crate::render::{known, spoken};
use crate::texts::Texts;
use crate::weigh::triggered;
use crate::{group, jobs, peers, shell};

/// 一次调用的标题、没成的原因最多这么多字节。
const TITLE: usize = 200;
/// 后台命令的一份回报、监视的几行、人用 `!` 跑的命令最多这么多字节。
const REPORT: usize = 800;
/// 一段的头一行写的谁（[`Assembler::outlined`](miyu_kernel::assemble::Assembler::outlined) 的摘要也在内）。
const WHO: [&str; 5] = ["user", "assistant", "group chat", "report", "summary"];
/// 照先后找标题的参数：说明最好，没有的照它动的东西。
const NAMED: [&str; 12] = [
    "description",
    "title",
    "command",
    "file_path",
    "path",
    "pattern",
    "query",
    "url",
    "name",
    "prompt",
    "message",
    "text",
];

/// 检查点后面第 `upto` 条及以前的清单，一轮一份：一轮从上一轮结束以后算起，到它自己结束；最后没结束的也是一份。`said` 是
/// 人的一句话至多多少 token。
pub(crate) fn outline(history: &History, upto: Seq, said: u64, texts: &Texts) -> Vec<Listed> {
    let said = usize::try_from(said.saturating_mul(BYTES_PER_TOKEN)).unwrap_or(usize::MAX);
    let ordered: Vec<&Event> = history
        .ordered()
        .into_iter()
        .filter(|event| event.seq <= upto)
        .collect();
    let results: BTreeMap<CallId, (Seq, &ToolResult)> = ordered
        .iter()
        .filter_map(|event| match &event.body {
            Body::ToolResult(result) => Some((result.call_id, (event.seq, result.as_ref()))),
            _ => None,
        })
        .collect();
    let answered = ordered
        .iter()
        .filter_map(|event| match &event.body {
            Body::QuestionAnswered(answered) => Some(answered.call_id),
            _ => None,
        })
        .collect();
    let mut writer = Writer {
        history,
        texts,
        said,
        results,
        answered,
        rans: shell::rans(history),
        text: String::new(),
        chat: None,
    };
    let mut turns = Vec::new();
    let mut last = None;
    for event in ordered {
        writer.write(event);
        last = last.max(Some(event.seq));
        if matches!(event.body, Body::TurnEnded(_)) {
            turns.extend(writer.cut(last));
        }
    }
    turns.extend(writer.cut(last));
    turns
}

/// 写到一半的一轮。
struct Writer<'a> {
    history: &'a History,
    texts: &'a Texts,
    /// 人的一句话至多多少字节。
    said: usize,
    /// 这一段里的工具结果，照调用编号。
    results: BTreeMap<CallId, (Seq, &'a ToolResult)>,
    /// 人答过的那几次提问：结果是人说的话，留原文。
    answered: BTreeSet<CallId>,
    /// 人用 `!` 跑的命令的结果，照那一句的序号。
    rans: BTreeMap<Seq, &'a miyu_kernel::event::ShellRan>,
    text: String,
    /// 攒着的群里旁听的几行：第一条、最后一条、字。
    chat: Option<(Seq, Seq, String)>,
}

impl Writer<'_> {
    /// 写一条事件；不进清单的什么都不写。
    fn write(&mut self, event: &Event) {
        let seq = event.seq;
        match &event.body {
            Body::MessageUser(message)
                if message.venue.as_ref().is_some_and(|venue| venue.ambient)
                    && !triggered(self.history, seq) =>
            {
                self.overhear(event);
            }
            Body::VenueDelivered(_) => self.overhear(event),
            Body::MessageUser(message) if message.shell => {
                let blocks = shell::spoken(message, self.rans.get(&seq).copied(), self.texts);
                self.entry(seq, "user", &words(&blocks), REPORT);
            }
            Body::MessageUser(message) => {
                let blocks = known(&message.blocks);
                let blocks = spoken(self.history, event, message, blocks, self.texts);
                self.entry(seq, "user", &words(&blocks), self.said);
            }
            Body::MessageAssistant(reply) => {
                let who = match reply.interrupted {
                    true => "assistant (cut off)",
                    false => "assistant",
                };
                let mut said = Vec::new();
                for block in &reply.blocks {
                    match block {
                        Block::ToolCall(call) => {
                            self.reply(seq, who, &mut said);
                            let result = self.results.get(&call.call_id).copied();
                            let at = result.map_or(seq, |(at, _)| at);
                            let failed = result.map_or(String::new(), |(_, result)| failed(result));
                            let target = result
                                .filter(|(_, result)| result.status == ToolStatus::Ok)
                                .and_then(|_| reply.tool_targets.get(&call.call_id));
                            self.tool(at, &call.name, &call.args, &failed, target);
                            if let Some((_, result)) = result
                                && self.answered.contains(&call.call_id)
                            {
                                self.entry(at, "user", &words(&result.blocks), self.said);
                            }
                        }
                        Block::HostedTool(tool) => {
                            self.reply(seq, who, &mut said);
                            self.tool(seq, &tool.name, &tool.args, "", None);
                        }
                        Block::Text(text) => said.push(text.text.as_str()),
                        _ => {}
                    }
                }
                self.reply(seq, who, &mut said);
            }
            Body::ChildReported(_) | Body::JobReported(_) | Body::JobLines(_) => {
                let most = match &event.body {
                    Body::ChildReported(_) => self.said,
                    _ => REPORT,
                };
                let report = self
                    .texts
                    .jobs
                    .as_ref()
                    .and_then(|jobs| jobs::report(self.history, &event.body, jobs));
                self.entry(seq, "report", report.as_deref().unwrap_or_default(), most);
            }
            Body::PeerIdle(notice) => {
                let notice = peers::idle(notice, self.texts.peers.as_ref());
                self.entry(seq, "report", notice.as_deref().unwrap_or_default(), REPORT);
            }
            Body::TurnEnded(ended) if ended.reason != EndReason::Completed => {
                let reason = ended.reason.as_str();
                self.line(&format!("#{seq} turn ended: {reason}\n\n"));
            }
            _ => {}
        }
    }

    /// 群里旁听的一行，挨着的合成一段。
    fn overhear(&mut self, event: &Event) {
        let Some(line) = group::overheard(self.history, event, self.texts) else {
            return;
        };
        let (_, last, text) = self
            .chat
            .get_or_insert_with(|| (event.seq, event.seq, String::new()));
        *last = event.seq;
        text.push_str(line.trim_end());
        text.push('\n');
    }

    /// 她的一段回答；没有字的不写。
    fn reply(&mut self, seq: Seq, who: &str, said: &mut Vec<&str>) {
        let text = std::mem::take(said).concat();
        self.entry(seq, who, &text, usize::MAX);
    }

    /// 一段：头一行、字、空一行；字太长的只留头尾。
    fn entry(&mut self, seq: Seq, who: &str, text: &str, most: usize) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let omitted = self
            .texts
            .outline
            .as_ref()
            .map_or("", |outline| outline.omitted.as_str());
        let text = excerpt(text, most, omitted);
        self.line(&format!("#{seq} {who}\n{}\n\n", plain(&text)));
    }

    /// 一次工具调用的一行。
    fn tool(
        &mut self,
        seq: Seq,
        name: &str,
        args: &str,
        failed: &str,
        target: Option<&ToolTarget>,
    ) {
        let title = match target {
            Some(ToolTarget::Invoke { name: actual })
                if name == miyu_kernel::tool::PLUGIN_INVOKE =>
            {
                invocation(actual, args).unwrap_or_else(|| title(args))
            }
            _ => title(args),
        };
        let colon = if title.is_empty() { "" } else { ": " };
        self.line(&format!("#{seq} {name}{colon}{title}{failed}\n"));
    }

    /// 写进去；攒着的旁听的先写。
    fn line(&mut self, text: &str) {
        self.flush();
        // 几行工具后面接别的，空一行。
        let tools = !self.text.is_empty() && !self.text.ends_with("\n\n");
        if tools && text.ends_with("\n\n") {
            self.text.push('\n');
        }
        self.text.push_str(text);
    }

    fn flush(&mut self) {
        if let Some((first, last, text)) = self.chat.take() {
            let which = match first == last {
                true => first.to_string(),
                false => format!("{first}-{last}"),
            };
            self.line(&format!("#{which} group chat\n{}\n", plain(&text)));
        }
    }

    /// 这一轮写完了；什么都没写的没有。
    fn cut(&mut self, upto: Option<Seq>) -> Option<Listed> {
        self.flush();
        let mut text = std::mem::take(&mut self.text);
        if text.is_empty() {
            return None;
        }
        if !text.ends_with("\n\n") {
            text.push('\n');
        }
        Some(Listed { upto: upto?, text })
    }
}

/// 别人写的字里，长得像一段的头一行的（`#12 user`），前面加一个 `\`：不加的话，群里谁都能编出一段主人说的话。
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if heads(line) {
            out.push('\\');
        }
        out.push_str(line);
    }
    out
}

/// 这一行是不是一段的头一行。
fn heads(line: &str) -> bool {
    let Some((which, who)) = line
        .trim_start()
        .strip_prefix('#')
        .and_then(|rest| rest.split_once(' '))
    else {
        return false;
    };
    which.starts_with(|c: char| c.is_ascii_digit())
        && which.chars().all(|c| c.is_ascii_digit() || c == '-')
        && WHO.iter().any(|name| who.trim_start().starts_with(name))
}

/// 几块里的字；图片、文件写成一个记号。
fn words(blocks: &[Block]) -> String {
    let mut text = String::new();
    for block in blocks {
        let piece = match block {
            Block::Text(said) => said.text.trim_end().to_string(),
            Block::Image(image) => match &image.name {
                Some(name) => format!("[image: {name}]"),
                None => "[image]".to_string(),
            },
            Block::File(file) => format!("[file: {}]", file.name),
            Block::Path(path) => format!("[file: {}]", path.path),
            _ => continue,
        };
        if !text.is_empty() && !piece.is_empty() {
            text.push('\n');
        }
        text.push_str(&piece);
    }
    text
}

/// 只给内核认过且成功的调用补上字段名。值、嵌套内容和工具输出都不进标题。
/// 放不下整组字段时只留名字，避免看起来像一份完整的参数表。
fn invocation(actual: &str, args: &str) -> Option<String> {
    let outer: serde_json::Value = serde_json::from_str(args).ok()?;
    if outer["name"] != actual || actual != short(actual) {
        return None;
    }
    let inner: serde_json::Value = serde_json::from_str(outer["arguments_json"].as_str()?).ok()?;
    let fields = inner.as_object()?;
    if fields.is_empty() || fields.len() > TITLE / 2 {
        return None;
    }
    let mut keys = fields.keys().map(String::as_str).collect::<Vec<_>>();
    if !keys
        .iter()
        .all(|key| miyu_kernel::tool::brief_argument(key))
    {
        return None;
    }
    keys.sort_unstable();
    let title = format!("{actual}({})", keys.join(","));
    (title.len() <= TITLE).then_some(title)
}

/// 一次调用的标题：参数里头一个说得出它在干什么的，只要第一行；都没有的照参数的原文。
fn title(args: &str) -> String {
    let parsed: Option<serde_json::Map<String, serde_json::Value>> =
        serde_json::from_str(args).ok();
    let named = parsed.as_ref().and_then(|args| {
        NAMED
            .iter()
            .filter_map(|key| args.get(*key)?.as_str())
            .find(|text| !text.trim().is_empty())
    });
    match (named, &parsed) {
        (Some(text), _) => short(text),
        (None, Some(args)) if args.is_empty() => String::new(),
        _ => short(args),
    }
}

/// 没成的写怎么没成，和输出的最后一行：多半就是原因；成了的是空的。
fn failed(result: &ToolResult) -> String {
    if result.status == ToolStatus::Ok {
        return String::new();
    }
    let output = words(&result.blocks);
    let last = output.lines().rev().find(|line| !line.trim().is_empty());
    match last {
        Some(last) => format!(" ({}: {})", result.status.as_str(), short(last)),
        None => format!(" ({})", result.status.as_str()),
    }
}

/// 第一行，太长的截掉。
fn short(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default().trim_end();
    if line.len() <= TITLE {
        return line.to_string();
    }
    format!("{}...", &line[..line.floor_char_boundary(TITLE)])
}

#[cfg(test)]
mod tests;
