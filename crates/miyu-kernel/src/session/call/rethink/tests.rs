//! 漏进正文的思考怎么认、怎么拆（施工 THS-2，`rethink.rs`）。整轮跑的在 `session/tests/scenario/rethink.rs`。

use super::*;
use crate::block::{Block, Private};
use crate::id::{DriverFamily, Seq};
use crate::raw::RawJson;

fn start(index: usize, kind: Kind) -> Delta {
    Delta::Start { index, kind }
}

fn text(index: usize, text: &str) -> Delta {
    Delta::Text {
        index,
        text: text.to_string(),
    }
}

/// 照先后收下 `deltas`，交回拆出来的增量和最后拼成的块（只看字：`t:`、`r:` 开头的是正文、思考，工具调用写名字）。
fn feed(deltas: Vec<Delta>) -> (Vec<Delta>, Vec<String>) {
    let (mut rethinking, mut accumulator) = (Rethinking::default(), Accumulator::default());
    let mut out = Vec::new();
    for delta in deltas {
        for piece in rethinking.split(&accumulator, delta) {
            accumulator.apply(piece.clone()).expect("拆出来的对得上");
            out.push(piece);
        }
    }
    let blocks = accumulator
        .finish(Seq::new(7).expect("合法的序号"))
        .into_iter()
        .map(|block| match block {
            Block::Text(text) => format!("t:{}", text.text),
            Block::Reasoning(thought) => format!("r:{}", thought.text),
            Block::ToolCall(call) => call.name,
            other => panic!("没有这种块：{other:?}"),
        })
        .collect();
    (out, blocks)
}

/// 一块正文，分成 `pieces` 这几段来，拼成的块。
fn said(pieces: &[&str]) -> Vec<String> {
    let mut deltas = vec![start(0, Kind::Text)];
    deltas.extend(pieces.iter().map(|piece| text(0, piece)));
    deltas.push(Delta::End { index: 0 });
    feed(deltas).1
}

#[test]
fn words_before_the_closing_tag_become_thinking_and_the_rest_a_new_answer() {
    assert_eq!(
        said(&["还得再想想。\n", "对了。\n</think>\n\n答案是 4。"]),
        ["r:还得再想想。\n对了。\n", "t:\n\n答案是 4。"]
    );
}

#[test]
fn the_tag_is_found_however_the_stream_cuts_it() {
    let whole = "再想想。\n</think>答案是 4。";
    let want = ["r:再想想。\n", "t:答案是 4。"];
    for (at, _) in whole.char_indices().skip(1) {
        assert_eq!(said(&[&whole[..at], &whole[at..]]), want, "在 {at} 切开");
    }
    let chars: Vec<String> = whole.chars().map(String::from).collect();
    let chars: Vec<&str> = chars.iter().map(String::as_str).collect();
    assert_eq!(said(&chars), want, "一个字一段");
}

#[test]
fn a_tag_that_came_in_two_pieces_is_cut_off_what_was_already_pushed() {
    let (out, _) = feed(vec![
        start(0, Kind::Text),
        text(0, "再想想。</thi"),
        text(0, "nk>好"),
    ]);
    assert_eq!(
        out[2..],
        [
            Delta::Rethink { index: 0, cut: 5 },
            Delta::End { index: 0 },
            start(1, Kind::Text),
            text(1, "好"),
        ]
    );
}

#[test]
fn a_tag_with_nothing_before_it_is_only_dropped() {
    assert_eq!(said(&["</think>", "答案是 4。"]), ["t:答案是 4。"]);
    assert_eq!(said(&["\n</think>答案是 4。"]), ["t:答案是 4。"]);
    // 分两段来的，前半截已经推出去了：照样收得干净。
    assert_eq!(said(&["</th", "ink>答案是 4。"]), ["t:答案是 4。"]);
}

#[test]
fn thinking_that_closed_more_than_once_is_all_thinking() {
    assert_eq!(
        said(&["一想。\n</think>\n二想。\n</think>\n答案。"]),
        ["r:一想。\n", "r:\n二想。\n", "t:\n答案。"]
    );
}

#[test]
fn an_opening_tag_at_the_start_is_dropped_and_its_partner_closes_the_thinking() {
    // 供应商不解这个格式、整段原样给的：收尾标签前面不是一句话的末尾也认。
    assert_eq!(
        said(&["<think>", "\n先想一下", "</think>", "\n\n答案。"]),
        ["r:\n先想一下", "t:\n\n答案。"]
    );
    assert_eq!(
        said(&["\n<think>想", "</think>答案。"]),
        ["r:想", "t:答案。"]
    );
    // 没等到收尾标签的，整块是思考，扣着的字不丢。
    assert_eq!(said(&["<think>", "想到一半</th"]), ["r:想到一半</th"]);
    // 空的一对什么都不留。
    assert_eq!(said(&["<think>\n", "\n</think>", "答案。"]), ["t:答案。"]);
    // 收完又开一次的也认。
    assert_eq!(
        said(&["<think>一想</think>", "<think>二想</think>答案。"]),
        ["r:一想", "r:二想", "t:答案。"]
    );
    // 收尾标签在哪儿切开都一样。
    let whole = "<think>想</think>答案。";
    for (at, _) in whole.char_indices().skip(OPEN.len()) {
        let want = ["r:想", "t:答案。"];
        assert_eq!(said(&[&whole[..at], &whole[at..]]), want, "在 {at} 切开");
    }
}

#[test]
fn thinking_behind_an_opening_tag_goes_out_as_thinking_right_away() {
    let (out, _) = feed(vec![
        start(0, Kind::Text),
        text(0, "\n"),
        text(0, "<think>\n"),
        text(0, "先想。"),
        text(0, "再想。</th"),
        text(0, "ink>好"),
        Delta::End { index: 0 },
    ]);
    assert_eq!(
        out[2..],
        [
            Delta::Rethink { index: 0, cut: 1 },
            text(0, "\n先想。"),
            text(0, "再想。"),
            Delta::End { index: 0 },
            start(1, Kind::Text),
            text(1, "好"),
            Delta::End { index: 1 },
        ]
    );
}

#[test]
fn a_stray_opening_tag_between_thoughts_does_not_swallow_the_answer() {
    // 接着想的从思考那一格来：标签丢掉，后面的正文是回答。
    let (_, blocks) = feed(vec![
        start(0, Kind::Reasoning),
        text(0, "先想。"),
        start(1, Kind::Text),
        text(1, "<think>"),
        text(0, "再想。"),
        text(1, "答案。"),
        Delta::End { index: 0 },
        Delta::End { index: 1 },
    ]);
    assert_eq!(blocks, ["r:先想。再想。", "t:答案。"]);
}

#[test]
fn an_answer_that_talks_about_the_tag_is_left_alone() {
    for whole in [
        "模型输出了</think>的标签，界面就以为想完了。",
        "用 `</think>` 收尾。",
        "说明：`。</think>` 也算。",
        "它写的是 \"</think>\"，不是别的。",
        "```\n想完了。\n</think>\n```\n上面是样子。",
        "写成这样：\n<think>\n想一下。\n</think>\n答案。",
        "用 `<think>` 开头：\n<think>\n想一下。\n</think>\n答案。",
        "没有标签的一句话。",
        "半个标签 </thin 也不动。",
    ] {
        assert_eq!(said(&[whole]), [format!("t:{whole}")], "{whole}");
    }
}

/// 思考 `thought` 以后供应商收了思考，正文分成 `pieces` 这几段来，拼成的块。
fn leaked(thought: &str, pieces: &[&str]) -> Vec<String> {
    let mut deltas = vec![start(0, Kind::Reasoning), text(0, thought)];
    deltas.push(start(1, Kind::Text));
    deltas.extend(pieces.iter().map(|piece| text(1, piece)));
    deltas.extend([Delta::End { index: 0 }, Delta::End { index: 1 }]);
    feed(deltas).1
}

#[test]
fn thinking_about_the_tag_itself_is_still_thinking() {
    // 2026-12-26 deepseek flash 真的这样来过：想的就是这个标签，写到头一个，供应商就收了思考。
    let thought = "The user wants samples with literal ` thinking ` and `";
    let rest = "` tags, one unclosed.\n\n1. `<think>先算</think>答案是 4。` — 见到 `<think>` 就进去。\n\
        2. unclosed <think> with no </think>.\nKeep it to three sentences.";
    let answer = "- 遇到 `</think>` 就切回正文。\n- 对 `<think>` 与 `</think>` 要留缓冲。";
    let whole = format!("{rest}</think>{answer}");
    let want = [
        format!("r:{thought}"),
        format!("r:{rest}"),
        format!("t:{answer}"),
    ];
    assert_eq!(leaked(thought, &[&whole]), want);
    for (at, _) in whole.char_indices().skip(1) {
        assert_eq!(
            leaked(thought, &[&whole[..at], &whole[at..]]),
            want,
            "在 {at} 切开"
        );
    }
}

#[test]
fn thinking_the_provider_tore_between_the_two_slots_is_put_back() {
    // 同一次：供应商见了 <think> 又切回思考，再见了 </think> 又切出来，两个标签都吃掉了，反引号对不上。
    let (_, blocks) = feed(vec![
        start(0, Kind::Reasoning),
        text(0, "先写样例，标签是 `"),
        start(1, Kind::Text),
        text(1, "` 这样的。\n遇到两次的忽略，"),
        text(0, "`` 当成字。遇到 `"),
        text(1, "` 在 `<think>` 前面的丢掉。\n想好了。</think>三句话："),
        text(1, "写成这样：\n<think>\n想。\n</think>\n答案。"),
        Delta::End { index: 0 },
        Delta::End { index: 1 },
    ]);
    assert_eq!(
        blocks,
        [
            "r:先写样例，标签是 ``` 当成字。遇到 `",
            "r:` 这样的。\n遇到两次的忽略，` 在 `<think>` 前面的丢掉。\n想好了。",
            "t:三句话：写成这样：\n<think>\n想。\n</think>\n答案。",
        ]
    );
}

#[test]
fn an_answer_that_goes_on_with_a_half_said_thought_is_thinking_from_its_first_word() {
    let (out, _) = feed(vec![
        start(0, Kind::Reasoning),
        text(0, "它写出了 `"),
        start(1, Kind::Text),
        text(1, "`，后面还在想"),
        text(1, "。</th"),
        text(1, "ink>好"),
    ]);
    assert_eq!(
        out[3..],
        [
            Delta::Rethink { index: 1, cut: 0 },
            text(1, "`，后面还在想"),
            text(1, "。"),
            Delta::End { index: 1 },
            start(2, Kind::Text),
            text(2, "好"),
        ]
    );
    // 引着说这个标签的不是收尾；吃掉的标签前面留着一个空格的，也是没说完。
    let rest = " tags. We see stray \"</think>\" there, then \"<think>\". Done.";
    assert_eq!(
        leaked(
            "samples with thinking and ",
            &[&format!("{rest}</think>好")]
        ),
        ["r:samples with thinking and ", &format!("r:{rest}"), "t:好"]
    );
    // 空格先来的，等到第一个字再认。
    assert_eq!(
        leaked("The tags are", &[" ", "literal text.", "</think>好"]),
        ["r:The tags are", "r: literal text.", "t:好"]
    );
    // 一直没等到收尾标签的，是写到一半断了。
    assert_eq!(leaked("标签 `", &["` 这样"]), ["r:标签 `", "r:` 这样"]);
}

#[test]
fn a_thought_that_ended_well_the_second_time_gives_way_to_the_answer() {
    // 供应商把真的收尾标签吃掉了，正文里再也等不到：看思考这一回收住了没有。
    let mut deltas = vec![
        start(0, Kind::Reasoning),
        text(0, "标签是 `"),
        start(1, Kind::Text),
        text(1, "` 这样，再看 `"),
        text(0, "里面。想好了。"),
        text(1, "答案"),
        text(1, "是 4。"),
    ];
    assert_eq!(
        feed(deltas.clone()).1,
        [
            "r:标签是 `里面。想好了。",
            "r:` 这样，再看 `",
            "t:答案是 4。"
        ]
    );
    // 其实还没想完的，等收尾标签来了再改。
    deltas.push(text(1, "再核对一遍。</think>就是 4。"));
    assert_eq!(
        feed(deltas).1,
        [
            "r:标签是 `里面。想好了。",
            "r:` 这样，再看 `",
            "r:答案是 4。再核对一遍。",
            "t:就是 4。"
        ]
    );
}

#[test]
fn an_answer_after_a_thought_without_a_full_stop_is_still_an_answer() {
    for (thought, answer) in [
        ("简短回复，不带句号", "装的时候没改语言吧"),
        ("no colon", "pacman 一条命令"),
        ("想好了。", "`yay` 就行"),
        ("Keep short", "\n\n 缩进的一行"),
        ("写完了\n", "，接着说"),
    ] {
        let want = [format!("r:{thought}"), format!("t:{answer}")];
        assert_eq!(leaked(thought, &[answer]), want, "{thought}");
    }
}

#[test]
fn a_code_block_the_provider_cut_in_half_is_counted_from_where_it_began() {
    // 样子写在围栏里，围栏的上半截在思考里。
    let thought = "样例一：\n```\n用户问的是怎么解析。";
    let rest = "好的，我来回答。</think>\n```\n再写两段。想好了。";
    assert_eq!(
        leaked(thought, &[&format!("{rest}</think>结论：用状态机。")]),
        [
            format!("r:{thought}"),
            format!("r:{rest}"),
            "t:结论：用状态机。".to_string()
        ]
    );
    // 思考好好收住的，回答里自己的围栏照旧。
    let answer = "```\n想完了。\n</think>\n```\n上面是样子。";
    assert_eq!(
        leaked("想好了。", &[answer]),
        ["r:想好了。".to_string(), format!("t:{answer}")]
    );
}

#[test]
fn blocks_after_the_split_keep_their_own_place() {
    // 驱动那边工具调用是第 2 块，拆开以后是第 3 块。
    let call = Kind::ToolCall {
        name: "read".to_string(),
    };
    let (out, blocks) = feed(vec![
        start(0, Kind::Reasoning),
        text(0, "先想。"),
        Delta::End { index: 0 },
        start(1, Kind::Text),
        text(1, "再想。</think>我看看。"),
        Delta::End { index: 1 },
        start(2, call.clone()),
        text(2, "{}"),
        Delta::End { index: 2 },
    ]);
    assert_eq!(blocks, ["r:先想。", "r:再想。", "t:我看看。", "read"]);
    assert_eq!(
        out[out.len() - 4..],
        [
            Delta::End { index: 2 },
            start(3, call),
            text(3, "{}"),
            Delta::End { index: 3 },
        ]
    );
}

#[test]
fn a_stream_without_the_tag_passes_through_untouched() {
    // 思考、正文交错着来的，编号、先后都不变；思考里写到这个标签的不归这里管。
    let deltas = vec![
        start(0, Kind::Reasoning),
        text(0, "想。</think>还在想。"),
        start(1, Kind::Text),
        text(1, "好"),
        text(0, "接着想。"),
        text(1, "的。"),
        Delta::End { index: 0 },
        Delta::End { index: 1 },
        Delta::Truncated,
    ];
    assert_eq!(feed(deltas.clone()).0, deltas);
}

#[test]
fn what_the_provider_keeps_with_the_answer_stays_with_the_answer() {
    let phase = Private {
        driver: DriverFamily::parse("openai-responses").expect("名字合写法"),
        data: RawJson::of(&serde_json::json!({"phase": "final_answer"})).expect("合法的 JSON"),
    };
    let (mut rethinking, mut accumulator) = (Rethinking::default(), Accumulator::default());
    for delta in [
        start(0, Kind::Text),
        Delta::Private {
            index: 0,
            private: phase.clone(),
        },
        text(0, "再想。</think>好。"),
    ] {
        for piece in rethinking.split(&accumulator, delta) {
            accumulator.apply(piece).expect("对得上");
        }
    }
    let kept: Vec<Option<Private>> = accumulator
        .finish(Seq::new(7).expect("合法的序号"))
        .into_iter()
        .map(|block| match block {
            Block::Text(text) => text.private,
            Block::Reasoning(thought) => thought.private,
            other => panic!("没有这种块：{other:?}"),
        })
        .collect();
    assert_eq!(kept, [None, Some(phase)]);
}

#[test]
fn a_delta_for_a_block_that_never_started_is_still_refused() {
    let mut rethinking = Rethinking::default();
    let accumulator = Accumulator::default();
    let pieces = rethinking.split(&accumulator, text(2, "x"));
    assert_eq!(pieces, [text(2, "x")]);
    let mut accumulator = accumulator;
    assert!(accumulator.apply(text(2, "x")).is_err());
}
