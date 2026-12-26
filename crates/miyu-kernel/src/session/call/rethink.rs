//! 漏进正文的思考（施工 THS-2，`internal/blueprint/kernel/session.md`「漏进正文的思考」）：模型在思考中途写出了收尾标签，供应商
//! 见了就收了思考，可是模型还在想：接着想的那一截从正文那一格来，想完了再写一次 `</think>`，后面才是回答。头把思考画成想完
//! 了，想的那一截当成回答；平台桥照它发进群里，它落进日志又成了下一次请求里她说过的话。
//!
//! 正文里来了这样一个 `</think>`，它前面这一块正文就都是思考：那一块改成思考（[`Delta::Rethink`]）、收掉，后面的字另起一块
//! 正文。回答还没写完时分不出，已经推给头的字照这一条改。三家驱动、扩展驱动的增量都经过这里，在这一处管住。
//!
//! 认得严，宁可漏、不错截（[`closes`]）：回答里讲到这个标签的（代码里的、一句话中间的、有开头标签配着的）照旧是正文。一块正文
//! 开头就是 `<think>` 的，是标签自己漏了出来，后面就是思考：不等收尾标签，当场改成思考接着推（[`Tagged`]），到 `</think>` 为止。
//! 思考断在半句、正文又像是接着那半句写的（[`cut_short`]），也当场改。

use crate::accumulate::{Accumulator, Delta, Kind, blank};
use crate::block::Private;

/// 思考的收尾标签。
const CLOSE: &str = "</think>";
/// 思考的开头标签。
const OPEN: &str = "<think>";

/// 一次响应里认到哪了：拆出来的正文多占了编号，驱动给的编号照它换成累积器里的。
#[derive(Debug, Default)]
pub(in crate::session) struct Rethinking {
    /// 驱动的第几块，现在是累积器里的第几块。
    at: Vec<usize>,
    /// 累积器里已经开了几块。
    opened: usize,
    /// 当场认出是思考的那一块，还没等到收尾标签。
    tagged: Option<Tagged>,
    /// 上一段字是思考那一格来的：正文接着来的字要看是不是还在想。里面是那以后正文来过的空白。
    turning: Option<String>,
    /// 正文出过字以后，思考又来过字，还没等到收尾标签：供应商照字里的标签来回切，正文那一块是漏出来的思考。
    torn: bool,
}

/// 当场认出是思考的一块正文：开头是 `<think>` 的，或者接着没说完的思考写的。后面的都是思考，到 `</think>` 为止。一直没等到的
/// （多半是写到一半断了）整块算思考。
#[derive(Debug)]
struct Tagged {
    /// 累积器里的第几块。
    index: usize,
    /// 这一块正文的私有数据，留给收尾以后的那一块正文。
    private: Option<Private>,
    /// 改成思考时，已经交给累积器的末尾去掉几个字节：`<think>` 前面的空白。
    lead: usize,
    /// 接着没说完的思考写的，这里是前面挨着的思考和这一块到现在的字：想的多半就是这个标签，`</think>` 要照 [`closes`] 认。开头是
    /// `<think>` 的没有，头一个 `</think>` 就是收尾。
    said: Option<(String, String)>,
    /// 已经改成思考了：来了第一个不是空白的字才改，空的 `<think></think>` 什么都不留。
    turned: bool,
    /// 扣着还没交的：头几个空白，或者末尾像是收尾标签前半截的几个字。
    kept: String,
}

impl Tagged {
    /// 又来了 `text`：交回要交给累积器的几段；等到了收尾标签的，再交回标签后面的字。
    fn take(&mut self, text: &str) -> (Vec<Delta>, Option<String>) {
        self.kept.push_str(text);
        let closing = self
            .kept
            .match_indices(CLOSE)
            .map(|(at, _)| at)
            .find(|&at| {
                self.said.as_ref().is_none_or(|(thought, said)| {
                    closes(thought, &format!("{said}{}", &self.kept[..at]), true)
                })
            });
        let (thought, rest) = match closing {
            Some(at) => (
                self.kept[..at].to_string(),
                Some(self.kept[at + CLOSE.len()..].to_string()),
            ),
            None => {
                let half = (1..CLOSE.len())
                    .rev()
                    .find(|&half| self.kept.ends_with(&CLOSE[..half]))
                    .unwrap_or(0);
                (self.kept[..self.kept.len() - half].to_string(), None)
            }
        };
        if !self.turned && blank(&thought) {
            return (Vec::new(), rest);
        }
        self.kept.drain(..thought.len());
        if let Some((_, said)) = &mut self.said {
            said.push_str(&thought);
        }
        let mut out = Vec::new();
        if !std::mem::replace(&mut self.turned, true) {
            out.push(Delta::Rethink {
                index: self.index,
                cut: self.lead,
            });
        }
        if !thought.is_empty() {
            out.push(Delta::Text {
                index: self.index,
                text: thought,
            });
        }
        (out, rest)
    }
}

impl Rethinking {
    /// 驱动的第 `index` 块是累积器里的第几块；还没开始的交回接下去的编号往后数，累积器照旧拒。
    pub(in crate::session) fn at(&self, index: usize) -> usize {
        self.at
            .get(index)
            .copied()
            .unwrap_or_else(|| self.opened + (index - self.at.len()))
    }

    /// 驱动的一段增量换成累积器的编号；正文里有收思考的标签的，拆成几段：标签前面的字、改成思考、收块、另起一块正文、标签
    /// 后面的字。`accumulator` 还没收下这一段。
    pub(super) fn split(&mut self, accumulator: &Accumulator, delta: Delta) -> Vec<Delta> {
        let mut delta = delta;
        let driver = match &mut delta {
            Delta::Start { index, .. }
            | Delta::Text { index, .. }
            | Delta::Private { index, .. }
            | Delta::Summary { index }
            | Delta::Outcome { index, .. }
            | Delta::Rethink { index, .. }
            | Delta::End { index } => {
                let driver = *index;
                *index = self.at(driver);
                driver
            }
            Delta::Truncated => return vec![delta],
        };
        // 开头标签后面，接着想的还是从思考那一格来的：供应商自己分得开，标签只是漏了一个，这一块照旧是正文。
        if self.tagged.as_ref().is_some_and(|tagged| !tagged.turned)
            && let Delta::Text { index, .. } = &delta
            && accumulator.kind(*index) == Some(&Kind::Reasoning)
        {
            self.tagged = None;
        }
        let mut out = match &delta {
            Delta::Text { index, text } => self.turn(accumulator, driver, *index, text),
            _ => Vec::new(),
        };
        if let Delta::Text { index, .. } = &mut delta {
            *index = self.at(driver);
        }
        out.extend(self.sort(accumulator, driver, delta));
        out
    }

    /// 驱动的第 `driver` 块、累积器的第 `index` 块又来了 `text`：思考和正文换了一次手的，看正文是不是还在想。
    fn turn(
        &mut self,
        accumulator: &Accumulator,
        driver: usize,
        index: usize,
        text: &str,
    ) -> Vec<Delta> {
        let guessed = self
            .tagged
            .as_ref()
            .filter(|tagged| tagged.index == index)
            .map(|tagged| tagged.said.is_some());
        if guessed.is_none() && accumulator.kind(index) == Some(&Kind::Reasoning) {
            let said = |&at: &usize| {
                accumulator
                    .writing(at)
                    .is_some_and(|(said, _)| !blank(said))
            };
            self.torn |= self.at.iter().any(said);
            self.turning = Some(String::new());
            return Vec::new();
        }
        let Some(gap) = self.turning.as_mut() else {
            return Vec::new();
        };
        gap.push_str(text);
        if blank(gap) {
            return Vec::new();
        }
        let start = self.turning.take().unwrap_or_default();
        // 刚换手以前的那一段思考：挨着这一块的，或者这一块正文后面又来的。
        let thinking = thought(accumulator, index);
        let more = cut_short(&thinking, &start);
        match (guessed, accumulator.writing(index)) {
            (None, Some((so_far, private))) if more => {
                let empty = blank(so_far);
                self.tagged = Some(Tagged {
                    index,
                    private: private.cloned(),
                    lead: if empty { so_far.len() } else { 0 },
                    said: Some((
                        thinking,
                        if empty {
                            String::new()
                        } else {
                            so_far.to_string()
                        },
                    )),
                    turned: false,
                    kept: if empty {
                        so_far.to_string()
                    } else {
                        String::new()
                    },
                });
                Vec::new()
            }
            // 这一回思考好好收住了：后面是回答。万一还在想，等收尾标签来了再改。
            (Some(true), _) if !more => {
                self.torn = true;
                let Some(tagged) = self.tagged.take() else {
                    return Vec::new();
                };
                let kept = (!tagged.kept.is_empty()).then_some(Delta::Text {
                    index,
                    text: tagged.kept,
                });
                let mut out: Vec<Delta> = kept.into_iter().collect();
                out.push(Delta::End { index });
                out.extend(self.answer(driver, tagged.private));
                out
            }
            _ => Vec::new(),
        }
    }

    /// 编号换过了的一段增量 `delta`（驱动的第 `driver` 块），照认到的分。
    fn sort(&mut self, accumulator: &Accumulator, driver: usize, delta: Delta) -> Vec<Delta> {
        let tagged = self.tagged.as_ref().map(|tagged| tagged.index);
        match delta {
            Delta::Text { index, text } if tagged == Some(index) => {
                self.think(accumulator, driver, &text)
            }
            Delta::End { index } if tagged == Some(index) => {
                // 没等到收尾标签：扣着的是思考里的字。
                let tagged = self.tagged.take().filter(|tagged| tagged.turned);
                let kept = tagged.map(|tagged| tagged.kept).unwrap_or_default();
                let text = (!kept.is_empty()).then_some(Delta::Text { index, text: kept });
                text.into_iter().chain([delta]).collect()
            }
            Delta::Start { index, .. } if index == self.opened => {
                self.at.push(index);
                self.opened += 1;
                vec![delta]
            }
            Delta::Text { index, text } => match accumulator.writing(index) {
                Some((so_far, private)) => {
                    let private = private.cloned();
                    self.rethink(accumulator, driver, (so_far, private), text)
                }
                // 刚另起的一块正文，累积器还没见过。
                None if index + 1 == self.opened && accumulator.kind(index).is_none() => {
                    self.rethink(accumulator, driver, ("", None), text)
                }
                None => vec![Delta::Text { index, text }],
            },
            _ => vec![delta],
        }
    }

    /// 开头是 `<think>` 的那一块（驱动的第 `driver` 块）又来了 `text`。
    fn think(&mut self, accumulator: &Accumulator, driver: usize, text: &str) -> Vec<Delta> {
        let Some(tagged) = self.tagged.as_mut() else {
            return Vec::new();
        };
        let (mut out, rest) = tagged.take(text);
        let Some(rest) = rest else {
            return out;
        };
        let (turned, private) = (tagged.turned, tagged.private.take());
        self.tagged = None;
        if turned {
            out.push(Delta::End {
                index: self.at(driver),
            });
            out.extend(self.answer(driver, private.clone()));
        }
        if !rest.is_empty() {
            out.extend(self.rethink(accumulator, driver, ("", private), rest));
        }
        out
    }

    /// 驱动的第 `driver` 块接着写进新的一块正文，带上它的私有数据。
    fn answer(&mut self, driver: usize, private: Option<Private>) -> Vec<Delta> {
        let index = self.opened;
        self.at[driver] = index;
        self.opened += 1;
        let start = Delta::Start {
            index,
            kind: Kind::Text,
        };
        let private = private.map(|private| Delta::Private { index, private });
        [start].into_iter().chain(private).collect()
    }

    /// 驱动的第 `driver` 块正文，到现在是 `so_far`，又来了 `text`。
    fn rethink(
        &mut self,
        accumulator: &Accumulator,
        driver: usize,
        (so_far, private): (&str, Option<Private>),
        text: String,
    ) -> Vec<Delta> {
        // 开头的标签在供应商那边是一个词元，一段里来全。
        if blank(so_far)
            && let Some(rest) = text.trim_start().strip_prefix(OPEN)
        {
            self.tagged = Some(Tagged {
                index: self.at(driver),
                private,
                lead: so_far.len(),
                said: None,
                turned: false,
                kept: String::new(),
            });
            return self.think(accumulator, driver, rest);
        }
        // 标签可能分几段来：前半截在上一段的末尾。
        let from = so_far.floor_char_boundary(so_far.len().saturating_sub(CLOSE.len() - 1));
        if !format!("{}{text}", &so_far[from..]).contains(CLOSE) {
            return vec![Delta::Text {
                index: self.at(driver),
                text,
            }];
        }
        let whole = format!("{so_far}{text}");
        let mut thought = thought(accumulator, self.at(driver));
        let mut out = Vec::new();
        // 这一块从 `block` 起，`sent` 以前的已经交给累积器了。
        let (mut block, mut sent, mut look) = (0, so_far.len(), from);
        while let Some(at) = whole[look..].find(CLOSE).map(|found| look + found) {
            look = at + CLOSE.len();
            if !closes(&thought, &whole[block..at], self.torn) {
                continue;
            }
            let index = self.at(driver);
            // 标签前面什么都没写的，只是一个多出来的标签：连同空白丢掉，这一块接着写。
            if sent <= at && blank(&whole[block..at]) {
                (block, sent) = (look, look);
                continue;
            }
            if at > sent {
                out.push(Delta::Text {
                    index,
                    text: whole[sent..at].to_string(),
                });
            }
            let cut = sent.saturating_sub(at);
            out.push(Delta::Rethink { index, cut });
            out.push(Delta::End { index });
            out.extend(self.answer(driver, private.clone()));
            thought.push_str(&whole[block..at]);
            self.torn = false;
            (block, sent) = (look, look);
        }
        if whole.len() > sent {
            out.push(Delta::Text {
                index: self.at(driver),
                text: whole[sent..].to_string(),
            });
        }
        out
    }
}

/// 第 `index` 块前面挨着的思考，连起来。
fn thought(accumulator: &Accumulator, index: usize) -> String {
    let before: Vec<_> = accumulator.so_far().take(index).collect();
    let from = before
        .iter()
        .rposition(|block| *block.kind != Kind::Reasoning)
        .map_or(0, |at| at + 1);
    before[from..].iter().map(|block| block.text).collect()
}

/// `before` 是一块正文里 `</think>` 前面的字，`thought` 是这一块前面挨着的思考，`torn` 是思考和正文来回切过
/// （[`Rethinking::torn`]）：这个标签是不是模型真的在收思考。三样都要：
///
/// - 不在代码里：围栏都收住了，这一行里的反引号成对。供应商在代码写到一半的地方收了思考的，前半截在 `thought` 里，连起来数；
/// - 前面没有落单的 `<think>`：有的是成对写出来的，在讲这个格式。代码里写的不算，模型想的就是这个标签时到处都是。来回切过的、
///   思考断在代码中间的，这一块准是漏出来的，不看这一样：被供应商吃掉的标签留下的缺口，叫反引号对不上；
/// - 前面一句话说完了：挨着的是换行、句末的标点或者收住的括号、引号。讲到它的话多半在句子中间（「输出了 `</think>` 的标签」）。
///
/// 一个字都没写的也算：供应商收了思考，标签自己多出来了。
fn closes(thought: &str, before: &str, torn: bool) -> bool {
    if blank(before) {
        return true;
    }
    let mut fenced = thought.lines().filter(|line| fence(line)).count() % 2 == 1;
    // 头一行接着思考的最后一行写的，反引号也接着数。
    let tail = thought.rsplit('\n').next().unwrap_or_default();
    let mut quoted =
        !fenced && !fence(tail) && tail.matches('`').count() % 2 == 1 && cut_short(thought, before);
    let leaked = torn || fenced || quoted;
    let mut open = 0_usize;
    for (at, line) in before.split('\n').enumerate() {
        quoted &= at == 0;
        if fence(line) {
            (fenced, quoted) = (!fenced, false);
            continue;
        }
        if fenced {
            continue;
        }
        for (at, piece) in line.split('`').enumerate() {
            quoted ^= at > 0;
            if !quoted {
                open = (open + piece.matches(OPEN).count())
                    .saturating_sub(piece.matches(CLOSE).count());
            }
        }
    }
    if fenced || quoted || (open > 0 && !leaked) {
        return false;
    }
    let line = before.rsplit('\n').next().unwrap_or(before).trim();
    // 挨着一个没收住的引号，是引着说这个标签（`stray "</think>"`）。
    if line.ends_with('"') && line.matches('"').count() % 2 == 1 {
        return false;
    }
    line.is_empty() || line.ends_with(|c| ENDS.contains(c))
}

/// 思考 `thought` 断在半句，正文的开头 `start` 又像是接着那半句写的：供应商见了思考里的标签就收了思考。两样都要，一样都没有的
/// 照旧是正文：
///
/// - 思考的末尾不是换行、不是一句的末尾，或者停在代码里；
/// - 正文的头一个字是空格（后面跟着字）、收住的括号引号、反引号、句子中间的标点。
///
/// 照本机日志里 21532 次思考接着正文的数过：两样都有的一次都没有。
fn cut_short(thought: &str, start: &str) -> bool {
    let tail = thought.rsplit('\n').next().unwrap_or_default();
    let coded = thought.lines().filter(|line| fence(line)).count() % 2 == 1
        || (!fence(tail) && tail.matches('`').count() % 2 == 1);
    // 末尾的空格不算收住：标签给供应商吃掉了，前面常留一个。
    let said = thought.trim_end_matches(' ');
    let ended = said.is_empty() || said.ends_with(|c: char| c.is_whitespace() || ENDS.contains(c));
    let mut chars = start.chars();
    let goes_on = match chars.next() {
        Some(' ') => chars.next().is_some_and(|c| !c.is_whitespace()),
        Some('`') => !fence(start),
        Some(c) => ",，、;；:：)）]】}」』\"”'’".contains(c),
        None => false,
    };
    (coded || !ended) && goes_on
}

/// 一句话说完了的末尾。
const ENDS: &str = ".。!！?？…~～;；)）]】}」』\"”'’";

/// 这一行是不是代码的围栏。
fn fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

#[cfg(test)]
mod tests;
