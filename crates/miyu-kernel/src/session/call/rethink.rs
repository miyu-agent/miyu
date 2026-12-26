//! 漏进正文的思考（施工 THS-2，`internal/blueprint/kernel/session.md`「漏进正文的思考」）：模型在思考中途写出了收尾标签，供应商
//! 见了就收了思考，可是模型还在想：接着想的那一截从正文那一格来，想完了再写一次 `</think>`，后面才是回答。头把思考画成想完
//! 了，想的那一截当成回答；平台桥照它发进群里，它落进日志又成了下一次请求里她说过的话。
//!
//! 正文里来了这样一个 `</think>`，它前面这一块正文就都是思考：那一块改成思考（[`Delta::Rethink`]）、收掉，后面的字另起一块
//! 正文。回答还没写完时分不出，已经推给头的字照这一条改。三家驱动、扩展驱动的增量都经过这里，在这一处管住。
//!
//! 认得严，宁可漏、不错截（[`closes`]）：回答里讲到这个标签的（代码里的、一句话中间的、有开头标签配着的）照旧是正文。一块正文
//! 开头就是 `<think>` 的，是标签自己漏了出来，后面就是思考：不等收尾标签，当场改成思考接着推（[`Tagged`]），到 `</think>` 为止。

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
    /// 开头是 `<think>` 的那一块，还没等到收尾标签。
    tagged: Option<Tagged>,
}

/// 开头是 `<think>` 的一块正文：后面的都是思考，到 `</think>` 为止。一直没等到的（多半是写到一半断了）整块算思考。
#[derive(Debug)]
struct Tagged {
    /// 累积器里的第几块。
    index: usize,
    /// 这一块正文的私有数据，留给收尾以后的那一块正文。
    private: Option<Private>,
    /// `<think>` 前面有几个字节的空白已经交给累积器了。
    lead: usize,
    /// 已经改成思考了：来了第一个不是空白的字才改，空的 `<think></think>` 什么都不留。
    turned: bool,
    /// 扣着还没交的：头几个空白，或者末尾像是收尾标签前半截的几个字。
    kept: String,
}

impl Tagged {
    /// 又来了 `text`：交回要交给累积器的几段；等到了收尾标签的，再交回标签后面的字。
    fn take(&mut self, text: &str) -> (Vec<Delta>, Option<String>) {
        self.kept.push_str(text);
        let (thought, rest) = match self.kept.split_once(CLOSE) {
            Some((thought, rest)) => (thought.to_string(), Some(rest.to_string())),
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
        let tagged = self.tagged.as_ref().map(|tagged| tagged.index);
        match delta {
            Delta::Text { index, text } if tagged == Some(index) => self.think(driver, &text),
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
                    self.rethink(driver, so_far, private, text)
                }
                None => vec![Delta::Text { index, text }],
            },
            _ => vec![delta],
        }
    }

    /// 开头是 `<think>` 的那一块（驱动的第 `driver` 块）又来了 `text`。
    fn think(&mut self, driver: usize, text: &str) -> Vec<Delta> {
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
            out.extend(self.rethink(driver, "", private, rest));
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
        driver: usize,
        so_far: &str,
        private: Option<Private>,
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
                turned: false,
                kept: String::new(),
            });
            return self.think(driver, rest);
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
        let mut out = Vec::new();
        // 这一块从 `block` 起，`sent` 以前的已经交给累积器了。
        let (mut block, mut sent, mut look) = (0, so_far.len(), from);
        while let Some(at) = whole[look..].find(CLOSE).map(|found| look + found) {
            look = at + CLOSE.len();
            if !closes(&whole[block..at]) {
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

/// `before` 是一块正文里 `</think>` 前面的字：这个标签是不是模型真的在收思考。三样都要：
///
/// - 前面没有 `<think>`：有的是成对写出来的，在讲这个格式；
/// - 不在代码里：前面的围栏都收住了，这一行里的反引号成对；
/// - 前面一句话说完了：挨着的是换行、句末的标点或者收住的括号、引号。讲到它的话多半在句子中间（「输出了 `</think>` 的标签」）。
///
/// 一个字都没写的也算：供应商收了思考，标签自己多出来了。
fn closes(before: &str) -> bool {
    if before.contains(OPEN) {
        return false;
    }
    let fences = before
        .lines()
        .filter(|line| line.trim_start().starts_with("```"))
        .count();
    let line = before.rsplit('\n').next().unwrap_or(before);
    if fences % 2 == 1 || line.matches('`').count() % 2 == 1 {
        return false;
    }
    const ENDS: &str = ".。!！?？…~～;；)）]】}」』\"”'’";
    line.trim().is_empty() || line.trim_end().ends_with(|c| ENDS.contains(c))
}

#[cfg(test)]
mod tests;
