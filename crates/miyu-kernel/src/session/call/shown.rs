//! 主请求推给头的那几段（施工 BT-1 从 `call.rs` 挪出来，`internal/blueprint/kernel/session.md`「收回复」第 2 条）：私有数据不推；
//! 供应商侧工具的结果推截过的那一份；正文块扣着，出了第一个不是空白的字才推。
//!
//! 为什么扣正文：有的中转站在两次工具调用之间交一段只有空行的正文，或者开了一块正文一个字都不写就收了。头照正文把工具调用
//! 分段，这样的一块会把一轮回答切成十几段、段与段之间什么都不显示。三家驱动、扩展驱动的增量都经过这里，在这一处管住。
//! 块的编号照驱动给的不动：扣着的那一块头没见过，后面的块、私有数据、收块照旧对得上；头本来就按编号认块，不要求编号连着
//! （空块不进落盘的回复，`indexes` 早就写着错开的编号）。

use crate::accumulate::{Accumulator, Delta, Kind, blank, cut_outcome};
use crate::event::Piece;

/// 累积器收下 `delta` 以前，照它这时的样子算出这一段推给头的几段，照先后：
///
/// - 正文的开始先不推；扣着的正文来的字还是空白的不推，来了不是空白的字，补推开始，字连同攒下的空白一起推，和落盘的那一块
///   一字不差；扣到收全都是空白的，收块也不推。
/// - 别的照原样推一段：私有数据、写到上限不推，供应商侧工具的结果照累积器的截法截（[`cut_outcome`]）。
///
/// 增量对不上的，累积器会拒，算出来的这几段由会话丢掉，不推。
pub(super) fn shown(accumulator: &Accumulator, delta: &Delta) -> Vec<(usize, Piece)> {
    match delta {
        Delta::Start {
            kind: Kind::Text, ..
        } => Vec::new(),
        Delta::Start { index, kind } => vec![(*index, Piece::Start(kind.clone()))],
        Delta::Summary { index } => vec![(*index, Piece::Summary)],
        Delta::Text { index, text } => match accumulator.held(*index) {
            Some(_) if blank(text) => Vec::new(),
            Some(held) => vec![
                (*index, Piece::Start(Kind::Text)),
                (*index, Piece::Text(format!("{held}{text}"))),
            ],
            None => vec![(*index, Piece::Text(text.clone()))],
        },
        Delta::Outcome {
            index,
            text,
            failed,
        } => vec![(*index, Piece::Outcome(cut_outcome(text.clone(), *failed)))],
        // 头还没见过的，从头就是思考。
        Delta::Rethink { index, .. } if accumulator.held(*index).is_some() => {
            vec![(*index, Piece::Start(Kind::Reasoning))]
        }
        Delta::Rethink { index, cut } => vec![(*index, Piece::Rethink(*cut))],
        Delta::End { index } if accumulator.held(*index).is_some() => Vec::new(),
        Delta::End { index } => vec![(*index, Piece::End)],
        Delta::Private { .. } | Delta::Truncated => Vec::new(),
    }
}
