//! 混合压缩（`internal/blueprint/compaction.md` 第十六条，施工 CT-5，照 LiteMiyu 御剑版）：走完了的几轮换成清单，人的话、她的回答
//! 原样，工具一次一行标题，在本机写好，不请求模型。光换清单不够的才请模型写一份摘要，夹进清单里：
//!
//! - 没走完的那一轮太长：清单全留，摘要接在最后（`current`），那一轮走完以后下一次压缩就不带它了。还放得下时在后台写
//!   （`prepare.rs`），放不下了才停下来等；
//! - 清单超过窗口的两成、人附了要求：摘要放在最前，后面只留最近几轮的清单。
//!
//! 摘要没写成的光换清单接着干（施工 CT-6），不停住。
//!
//! 清单怎么写是组装器的事（[`crate::assemble::Assembler::outline`]）；这里管要不要请模型、几截怎么拼、上一次的怎么接着用。

use super::{Due, settle};
use crate::assemble::Listed;
use crate::estimate;
use crate::event::{Body, CompactTrigger, EndReason, Outline, Stretch};
use crate::id::Seq;
use crate::session::overflow::Passive;
use crate::session::turn::Stage;
use crate::session::{Outlining, Session};

/// 光换清单行不行，看到什么地步（[`Session::outline_enough`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Bar {
    /// 照规矩：长的一轮、太长的清单请模型写。
    Enough,
    /// 摘要连着没写成几次了：换完回到压缩线内就换，回不去的再请模型试一次。
    Tired,
    /// 这一次的摘要没写成：只要比压之前小就换。
    Any,
}

/// 压缩以后写什么。
#[derive(Debug)]
pub(in crate::session) enum Gist {
    /// 光换清单。
    Outline(Sheet),
    /// 模型写的摘要。
    Summary(String),
}

/// 一份清单，照先后三截。
#[derive(Debug, Default)]
pub(in crate::session) struct Sheet {
    /// 最早几轮合成的摘要。
    early: Option<Listed>,
    /// 一轮一份。
    turns: Vec<Listed>,
    /// 没走完的那一轮的摘要。
    current: Option<Listed>,
}

impl Sheet {
    /// 接起来，和哪一截是什么。
    fn compose(&self) -> (String, Outline) {
        let mut text = String::new();
        let mut stretch = |listed: &Listed| {
            text.push_str(&listed.text);
            Stretch {
                upto: listed.upto,
                bytes: listed.text.len() as u64,
            }
        };
        // 照先后：那份摘要讲到的后面还有的几段（那一轮接着干的），排在它后面。
        let early = self.early.as_ref().map(&mut stretch);
        let after = self.after_current();
        let mut turns: Vec<Stretch> = self.turns[..after].iter().map(&mut stretch).collect();
        let current = self.current.as_ref().map(&mut stretch);
        turns.extend(self.turns[after..].iter().map(&mut stretch));
        let outline = Outline {
            early,
            turns,
            current,
        };
        (text, outline)
    }

    /// 从第几段清单起排在 `current` 后面；没有 `current` 的是全部。
    fn after_current(&self) -> usize {
        let Some(current) = &self.current else {
            return self.turns.len();
        };
        self.turns
            .iter()
            .take_while(|listed| listed.upto <= current.upto)
            .count()
    }

    /// 照上一个检查点记着的几截拆开；对不上的（日志被改过）没有。`current` 讲到的后面还有几段的，以前的版本照样把它拼在最后，现在照
    /// 先后：`heads` 认一截字是不是讲到第几条为止的摘要，两种拼法哪一种对得上照哪一种。
    fn split(summary: &str, outline: &Outline, heads: impl Fn(&Listed) -> bool) -> Option<Sheet> {
        let after = outline
            .current
            .as_ref()
            .map_or(outline.turns.len(), |current| {
                let ahead = |turn: &&Stretch| turn.upto <= current.upto;
                outline.turns.iter().take_while(ahead).count()
            });
        [after, outline.turns.len()].into_iter().find_map(|at| {
            Sheet::split_at(summary, outline, at)
                .filter(|sheet| sheet.current.as_ref().is_none_or(&heads))
        })
    }

    /// 拆开：`current` 排在第 `at` 段清单前面。
    fn split_at(summary: &str, outline: &Outline, at: usize) -> Option<Sheet> {
        let mut rest = summary;
        let mut take = |stretch: &Stretch| {
            let (text, after) = rest.split_at_checked(usize::try_from(stretch.bytes).ok()?)?;
            rest = after;
            Some(Listed {
                upto: stretch.upto,
                text: text.to_string(),
            })
        };
        let early = match &outline.early {
            Some(stretch) => Some(take(stretch)?),
            None => None,
        };
        let (before, behind) = outline.turns.split_at_checked(at)?;
        let mut turns: Vec<Listed> = before.iter().map(&mut take).collect::<Option<_>>()?;
        let current = match &outline.current {
            Some(stretch) => Some(take(stretch)?),
            None => None,
        };
        for stretch in behind {
            turns.push(take(stretch)?);
        }
        let sheet = Sheet {
            early,
            turns,
            current,
        };
        rest.is_empty().then_some(sheet)
    }

    /// 除了没走完的那一轮的摘要，一共多少字节。
    fn lasting(&self) -> u64 {
        self.early
            .iter()
            .chain(&self.turns)
            .map(|listed| listed.text.len() as u64)
            .sum()
    }

    /// 只留最后几轮，合起来不超过 `most` 字节。
    fn keep_last(&mut self, most: u64) {
        let mut left = most;
        let kept = self
            .turns
            .iter()
            .rev()
            .take_while(|listed| {
                let fits = left.checked_sub(listed.text.len() as u64);
                left = fits.unwrap_or(left);
                fits.is_some()
            })
            .count();
        self.turns.drain(..self.turns.len() - kept);
    }
}

impl Session {
    /// 混合压缩的数；快照里没有的整份换成摘要。
    fn outlining(&self) -> Option<Outlining> {
        self.policy.compaction.as_ref()?.outline
    }

    /// 替代到第 `upto` 条的整份清单：上一个检查点的接着用，后面接上这一段的。上一次整份是摘要的，当最早的一截。不做混合压缩
    /// 的、什么都没说过的没有。
    fn sheet(&self, upto: Seq) -> Option<Sheet> {
        let numbers = self.outlining()?;
        let assembler = &self.policy.assembler;
        let listed = assembler.outline(&self.history, upto, numbers.said)?;
        let mut sheet = match self.history.checkpoint().map(|event| &event.body) {
            Some(Body::ContextCompacted(old)) if old.trigger != Some(CompactTrigger::Clear) => old
                .outline
                .as_ref()
                .and_then(|outline| {
                    Sheet::split(&old.summary, outline, |current| {
                        let head = assembler.outlined(current.upto, "-");
                        head.lines().next() == current.text.lines().next()
                    })
                })
                .unwrap_or_else(|| Sheet {
                    early: Some(Listed {
                        upto: old.upto,
                        text: assembler.outlined(old.upto, &old.summary),
                    }),
                    ..Sheet::default()
                }),
            _ => Sheet::default(),
        };
        // 那一轮走完了的，它的摘要不再带。
        sheet.current = sheet
            .current
            .filter(|current| self.finished().is_none_or(|done| done < current.upto));
        sheet.turns.extend(listed);
        let empty = sheet.early.is_none() && sheet.turns.is_empty();
        (!empty).then_some(sheet)
    }

    /// 有效历史里最后走完的一轮，结束在第几条。打断、出错、到了步数上限的不算走完：接着要干的还是它。
    fn finished(&self) -> Option<Seq> {
        self.history
            .events()
            .iter()
            .rev()
            .find_map(|event| match &event.body {
                Body::TurnEnded(ended) if ended.reason == EndReason::Completed => Some(event.seq),
                _ => None,
            })
    }

    /// 光换清单够不够（第十六条第 2 条）：先只换走完了的几轮，没走完的那一轮一个字不动，换完不到压缩线一半的就这样。不够的，
    /// 没走完的那一轮替代掉的不长就一起换，长的请模型写（只剩标题的话，她接不上自己做到哪了）；清单超过窗口的两成、换完还在压缩线
    /// 上面而摘要省得下的，也请模型写。摘要写不成的放宽，见 [`Bar`]。
    pub(in crate::session) fn outline_enough(&self, due: &Due, bar: Bar) -> Option<(Seq, Sheet)> {
        if due.instructions.is_some() {
            return None;
        }
        let numbers = self.outlining()?;
        let window = self.limits.as_ref()?.window;
        let line = self.line();
        let worth = |upto: Seq| {
            let sheet = self.sheet(upto)?;
            let (summary, outline) = sheet.compose();
            let after = self.used_after(upto, (&summary, Some(outline)), "")?;
            let listed = self.tokens(sheet.lasting());
            let within = |percent| window.is_none_or(|window| listed <= part(window, percent));
            // 清单已经不超过摘要那一份的，写摘要也省不下什么。
            let short = within(numbers.most_percent)
                && (line.is_none_or(|line| after <= line) || within(numbers.kept_percent));
            let fine = match bar {
                Bar::Enough => short,
                Bar::Tired => short || line.is_none_or(|line| after <= line),
                Bar::Any => true,
            };
            (after < due.used && fine).then_some((after, sheet))
        };
        // 压缩线算不出来的照压之前的一半看。
        let half = line.unwrap_or(due.used) / 2;
        if let Some(done) = self.finished().filter(|done| *done < due.upto)
            && let Some(done) = settle(&self.history.ordered(), done)
            && self.said_by(done)
            && let Some((after, sheet)) = worth(done)
            && after <= half
        {
            return Some((done, sheet));
        }
        let rest = self.finished().is_none_or(|done| done < due.upto);
        if rest && bar == Bar::Enough && self.long_turn(due.upto) {
            return None;
        }
        worth(due.upto).map(|(_, sheet)| (due.upto, sheet))
    }

    /// 摘要写不成的话，有没有清单可换：人要的没有。
    pub(in crate::session) fn outline_can(&self, due: &Due) -> bool {
        due.trigger != CompactTrigger::Manual && self.outline_enough(due, Bar::Any).is_some()
    }

    /// 自动压缩的摘要没写成、不再来了（施工 CT-6）：光换清单省得下的，记下换清单，回到准备好，交回真；人要的、省不下的交回假，
    /// 照失败算。`counts` 是算不算一次没写成：供应商只是叫多等一会儿的不算。
    pub(in crate::session) fn outline_instead(&mut self, due: Due, counts: bool) -> bool {
        if !self.outline_can(&due) {
            return false;
        }
        let Some(turn) = self.turn.as_mut() else {
            return false;
        };
        turn.passive = Some(Passive::Outline(due));
        turn.stage = Stage::Ready;
        // 重试的次数和主请求合用：摘要用掉的不算在接着发的主请求头上。被动压过的记号留着：重发还超长的照样算一次失败。
        turn.retries = 0;
        turn.stalled = false;
        if counts {
            self.not_written(false);
        }
        true
    }

    /// 检查点后面到第 `upto` 条为止，有人的话或者她的回答：有得换。
    fn said_by(&self, upto: Seq) -> bool {
        self.history.events().iter().any(|event| {
            event.seq <= upto
                && matches!(event.body, Body::MessageUser(_) | Body::MessageAssistant(_))
        })
    }

    /// 没走完的那一轮里，替代掉的那一段比尾巴还长：写一份摘要省得下东西。
    fn long_turn(&self, upto: Seq) -> bool {
        let (Some(price), Some(tail)) = (self.price(), self.tail_budget()) else {
            return false;
        };
        let weigh = self.weigh(&self.history, &price);
        let done = self.finished();
        let size = self
            .history
            .events()
            .iter()
            .filter(|event| event.seq <= upto && done.is_none_or(|done| event.seq > done))
            .map(|event| weigh.event(event))
            .fold(0, u64::saturating_add);
        self.scale().apply(size) >= tail
    }

    /// 写进检查点的字，和它由哪几截拼成（第十六条第 3 条）。`before` 是压之前的用量，`asked` 是人附了要求。
    pub(super) fn settle_gist(
        &self,
        gist: Gist,
        upto: Seq,
        before: u64,
        asked: bool,
    ) -> (String, Option<Outline>) {
        let summary = match gist {
            Gist::Outline(sheet) => {
                let (text, outline) = sheet.compose();
                return (text, Some(outline));
            }
            Gist::Summary(summary) => summary,
        };
        let (Some(numbers), Some(mut sheet)) = (self.outlining(), self.sheet(upto)) else {
            return (summary, None);
        };
        let base = self
            .limits
            .as_ref()
            .and_then(|limits| limits.window)
            .unwrap_or(before);
        let written = Listed {
            upto,
            text: self.policy.assembler.outlined(upto, &summary),
        };
        let current = !asked
            && self.finished().is_none_or(|done| done < upto)
            && self.long_turn(upto)
            && self.tokens(sheet.lasting()) <= part(base, numbers.most_percent);
        if current {
            sheet.current = Some(written);
        } else {
            let most = self
                .scale()
                .unapply(part(base, numbers.kept_percent))
                .saturating_mul(estimate::BYTES_PER_TOKEN);
            sheet.keep_last(most.saturating_sub(written.text.len() as u64));
            (sheet.early, sheet.current) = (Some(written), None);
        }
        let (text, outline) = sheet.compose();
        (text, Some(outline))
    }

    /// 这么多字节照本地估算折成的 token，真值的口径。
    pub(in crate::session) fn tokens(&self, bytes: u64) -> u64 {
        self.scale()
            .apply(bytes.div_ceil(estimate::BYTES_PER_TOKEN))
    }
}

/// `whole` 的百分之 `percent`。
fn part(whole: u64, percent: u64) -> u64 {
    whole.saturating_mul(percent) / 100
}

#[cfg(test)]
mod tests;
