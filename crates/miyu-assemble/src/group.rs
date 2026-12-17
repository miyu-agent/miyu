//! 群里的一行（施工 O-13 中，`internal/designs/18-通讯平台.md` 第九节，格式照旧版的群聊记录）：群会话里带 `venue`、不旁听的
//! `message.user` 渲染成一行一条，替掉原来的正文。
//!
//! `[14:02] 小林 (id=qq:10086, manager) [msg=8810]: 内容`，下面可选缩进的 `reply-to:`、`@mentions:` 两行。钟点照会话钉下的
//! 时区；`id=` 只在这一条的 `show_ids` 是真时写；身份只写 `owner`（主人对应表里有的）、`manager`（桥报的）。名字、正文、
//! 编号、带的东西的名字是不可信的，照模板的规矩转义成一行（`template::escape`）：伪造不出另一条记录；钟点、身份、`@all`、
//! `[you]` 是可信的，原样。图片、文件块照旧接在这一行后面交给驱动。
//!
//! 带的东西的记号（施工 O-33）：`[种类 #第几个: 名字, 大小]`，大小照 `size.rs` 写；O-33 起造的群会话（快照里有语音那一句）
//! 一条里不止一样的照先后从 1 数、每样标 `#n`（和 `fetch_media` 的 `index` 一个数法），语音后面接那一句；以前造的不标、
//! 不接，前缀一个字节不变。
//!
//! 合并转发（施工 O-34）：`venue.forwards` 在引用、@ 那两行下面缩进写（`forward.rs`）；快照里没有那几句的（O-34 以前造的）
//! 不写，只看得到正文里桥写的占位。
//!
//! 引用的那一条的内容（施工 QT-1，QT-2 起一律写）：带了 `venue.quoted` 的写在 `reply-to` 那一行下面，再缩进一层，写法同转发里的
//! 一条（`forward.rs` 的 `quoted`）；没带的照旧只写编号。只看这一条自己带的，同一份日志每次渲染一字不差。快照里没有转发那几句的
//! 同样不写。私聊照同一个写法（`reply`，`render.rs`）。
//!
//! 开一轮的那条前面的群聊近况在 `recent.rs`（施工 O-13 下）：两次触发之间的旁听、别的线替她发的话，一行一条。
//!
//! 行首那一段（钟点、发的人、编号、冒号）在 `head.rs`（施工 FT-1）：拼的和认的共用，内核照它认模型在回答后面编的一条。

use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{Event, Media, MediaKind, VenueDelivered, VenueMessage};
use miyu_kernel::id::ExternalId;
use miyu_kernel::origin::{By, Role};
use miyu_kernel::template::escape;
use miyu_kernel::time::Timestamp;

use crate::size::readable;
use crate::texts::{ForwardTexts, GroupChat};

/// 正文最多留多少字节（照旧版）：超了的在字的边界上截掉后面的。
const TEXT_LIMIT: usize = 4096;

/// 群里的人说的一条 `event`（`event.at` 说的、`event.by` 是谁）：`venue` 是平台的格，`blocks` 是内容块，`forward` 是转发
/// 那几行的字（快照里没有的是没有）。交回这一行，后面接着字以外的块。
pub(crate) fn line(
    event: &Event,
    venue: &VenueMessage,
    blocks: Vec<Block>,
    texts: &GroupChat,
    forward: Option<&ForwardTexts>,
) -> Vec<Block> {
    let (words, rest): (Vec<Block>, Vec<Block>) = blocks
        .into_iter()
        .partition(|block| matches!(block, Block::Text(_)));
    let line = record(
        event.at,
        &event.by,
        venue,
        &words,
        (texts, forward),
        ("", ""),
    );
    let mut out = vec![Block::Text(Text::new(line))];
    out.extend(rest);
    out
}

/// 一条的字：`[时刻] 发的人 [msg=编号]<mark>: 内容`，下面可选缩进的两行，再下面是转发那几行（有那几句的字才写）。`mark` 是
/// 编号后面的可信记号（撤回的，`recent.rs`），`quote` 接在引用的编号后面（判官看的那一条，`records.rs`），没有的是空的。
/// `words` 里只看文本块。
fn record(
    at: Timestamp,
    by: &By,
    venue: &VenueMessage,
    words: &[Block],
    (texts, forward): (&GroupChat, Option<&ForwardTexts>),
    (mark, quote): (&str, &str),
) -> String {
    let mut line = head::head(
        &at.local_clock(texts.offset),
        &sender(by, venue),
        &escape(&venue.msg),
        mark,
    );
    line.push_str(&content(by, venue, words, texts));
    if let Some(reply) = reply(venue, quote, 2, forward) {
        line.push('\n');
        line.push_str(&reply);
    }
    if let Some(mentions) = mentions(venue) {
        line.push_str("\n  @mentions: ");
        line.push_str(&mentions);
    }
    if let Some(block) = forward.and_then(|forward| forward::block(&venue.forwards, 2, forward)) {
        line.push('\n');
        line.push_str(&block);
    }
    line
}

/// 引用那一行：缩进 `indent` 格的 `reply-to: msg=编号`，后面接 `quote`（判官看的那一条，没有的是空的）；带了 `venue.quoted`
/// 的（施工 QT-1、QT-2）下面再缩进一层写出它，写法同转发里的一条，有转发那几句的字才写。行和行之间一个换行、最后不带换行。
/// 不引用的没有。群里那一行和私聊共用（`render.rs`）。
pub(crate) fn reply(
    venue: &VenueMessage,
    quote: &str,
    indent: usize,
    forward: Option<&ForwardTexts>,
) -> Option<String> {
    let reply_to = venue.reply_to.as_ref()?;
    let mut text = format!(
        "{}reply-to: msg={}{quote}",
        " ".repeat(indent),
        escape(reply_to)
    );
    if let (Some(quoted), Some(forward)) = (&venue.quoted, forward) {
        text.push('\n');
        text.push_str(&forward::quoted(quoted, indent + 2, forward));
    }
    Some(text)
}

/// 发的人：名字（没有的写平台身份），后面括号里是 `id=`（这一条 `show_ids`、又有名字的才写）和身份（`owner`、`manager`）。
fn sender(by: &By, venue: &VenueMessage) -> String {
    named(by, venue.name.as_deref(), venue.show_ids)
}

/// [`sender`] 的写法：`name` 是这一条报的名字（没有的写平台身份），`show_ids` 是这一条看不看得到身份。没有平台消息的主人
/// 那一行（`owner.rs`）照没有名字、看不到身份的写。
fn named(by: &By, name: Option<&str>, show_ids: bool) -> String {
    let (id, role) = match by {
        By::External(external) => {
            let role = match (external.owner, external.role) {
                (true, _) => Some("owner"),
                (false, Some(Role::Manager)) => Some("manager"),
                (false, _) => None,
            };
            (Some(&external.id), role)
        }
        // 群里的主人照理是外部身份；经对应表认出的本人也写 `owner`。
        By::Person(person) => (person.via.as_ref(), Some("owner")),
        _ => (None, None),
    };
    let shown = name.or(id.map(ExternalId::as_str)).unwrap_or_default();
    let mut notes = Vec::new();
    if let (true, Some(_), Some(id)) = (show_ids, name, id) {
        notes.push(format!("id={}", escape(id.as_str())));
    }
    notes.extend(role.map(str::to_string));
    if notes.is_empty() {
        escape(shown)
    } else {
        format!("{} ({})", escape(shown), notes.join(", "))
    }
}

/// 内容：戳一戳那一句（施工 VP-1，`poke.rs`），正文去掉前后空白、截到 [`TEXT_LIMIT`] 字节，带的东西空一格接在后面
/// （[`markers`]）；都没有的写 `no_text`。`by` 是发的人。
fn content(by: &By, venue: &VenueMessage, words: &[Block], texts: &GroupChat) -> String {
    let mut parts: Vec<String> = crate::poke::said(by, venue, texts.poke.as_ref())
        .into_iter()
        .collect();
    parts.extend(text_of(words));
    parts.extend(markers(&venue.media, texts.voice.as_deref()));
    if parts.is_empty() {
        texts.no_text.clone()
    } else {
        parts.join(" ")
    }
}

/// 正文：`words` 里的文本块用换行接起来，去掉前后空白、截到 [`TEXT_LIMIT`] 字节、转义；空的没有。
fn text_of(words: &[Block]) -> Option<String> {
    let joined = words
        .iter()
        .filter_map(|block| match block {
            Block::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    let text = cut(joined.trim(), TEXT_LIMIT);
    (!text.is_empty()).then(|| escape(text))
}

/// 一条带的东西的记号，照先后。`voice` 是语音那一句：有它的（O-33 起造的群会话）不止一样的标第几个、语音接这一句；
/// 没有的照以前写。
pub(crate) fn markers(media: &[Media], voice: Option<&str>) -> Vec<String> {
    let numbered = voice.is_some() && media.len() > 1;
    media
        .iter()
        .zip(1..)
        .map(|(item, number)| {
            let mut marker = marker(item, numbered.then_some(number));
            if let (MediaKind::Voice, Some(voice)) = (&item.kind, voice) {
                marker.push(' ');
                marker.push_str(voice);
            }
            marker
        })
        .collect()
}

/// 带的一样东西的记号：`[image]`；标第几个的 `[image #2]`；有名字、大小的冒号后面逗号隔开，`[file: 名字, 1.2 MB]`。
/// 名字照模板的规矩转义。
pub(crate) fn marker(item: &Media, number: Option<usize>) -> String {
    let mut head = item.kind.as_str().to_string();
    if let Some(number) = number {
        head.push_str(&format!(" #{number}"));
    }
    let details: Vec<String> = item
        .name
        .as_deref()
        .map(escape)
        .into_iter()
        .chain(item.size.map(readable))
        .collect();
    if details.is_empty() {
        format!("[{head}]")
    } else {
        format!("[{head}: {}]", details.join(", "))
    }
}

/// 不在群里的一条场所消息、没有内容块的（施工 O-13 补）：带的东西的记号一个文本块，空一格隔开；带的东西也没有的，没有。
/// 不标第几个、语音不接那一句，只多大小：这是 O-35 以前造的私聊会话的写法，O-35 起造的照 `private.rs` 写。
pub(crate) fn bare(venue: &VenueMessage) -> Option<Block> {
    let markers = markers(&venue.media, None);
    (!markers.is_empty()).then(|| Block::Text(Text::new(markers.join(" "))))
}

/// 缩进的 @ 那一行的内容：`@all`（@ 了全体成员）、`[you]`（@ 了她），看得到身份的再列 @ 了的人的平台身份；都没有的没有。
/// 看不到身份的，@ 了的人的名字在正文里（桥写成 `@名字`），不另写。
fn mentions(venue: &VenueMessage) -> Option<String> {
    let mut items = Vec::new();
    if venue.mentions_all {
        items.push("@all".to_string());
    }
    if venue.mentions_me {
        items.push("[you]".to_string());
    }
    if venue.show_ids {
        items.extend(venue.mentions.iter().map(|id| escape(id.as_str())));
    }
    (!items.is_empty()).then(|| items.join(", "))
}

/// `text` 最多留 `limit` 字节，截在字的边界上。
fn cut(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// 撤回的记号：发的人自己撤的、看不到身份的写 ` (recalled)`；别人撤的、看得到身份的写是谁撤的。
fn recall_mark(sender: &By, by: &ExternalId, show_ids: bool) -> String {
    let own = matches!(sender, By::External(external) if external.id == *by);
    if own || !show_ids {
        " (recalled)".to_string()
    } else {
        format!(" (recalled by {})", escape(by.as_str()))
    }
}

/// 别的线替她发进群里的一条：`[时刻] [you] [msg=编号]: 正文`，带的图每张一个 `[image]`。群聊近况、抽取的那一段（施工 E-8，
/// `recap.rs` 的 [`crate::recap::spoken`]）同一份写法。
pub(crate) fn you(event: &Event, delivered: &VenueDelivered, texts: &GroupChat) -> String {
    let clock = event.at.local_clock(texts.offset);
    head::head(&clock, "[you]", &escape(&delivered.msg), "") + &you_said(delivered, texts)
}

/// 她发进群里的一条的内容：正文，带的图每张一个 `[image]`；都没有的写 `no_text`。
fn you_said(delivered: &VenueDelivered, texts: &GroupChat) -> String {
    let mut parts = Vec::new();
    let text = cut(delivered.text.trim(), TEXT_LIMIT);
    if !text.is_empty() {
        parts.push(escape(text));
    }
    parts.extend(delivered.images.iter().map(|_| "[image]".to_string()));
    if parts.is_empty() {
        texts.no_text.clone()
    } else {
        parts.join(" ")
    }
}

mod forward;
mod head;
mod owner;
mod recent;
mod records;

pub(crate) use forward::block as forwarded;
pub(crate) use head::starts as starts_record;
pub(crate) use owner::{line as owner_line, speaks as owner_speaks};

pub(crate) use recent::{overheard, recent};
pub use records::{
    Picked, Records, Window, on_record, quoted_as, records, records_from, records_in,
};

#[cfg(test)]
mod tests;
