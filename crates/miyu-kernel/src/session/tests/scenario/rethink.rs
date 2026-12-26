//! 场景：思考中途写出收尾标签，后面还在想的那一截从正文来（施工 THS-2，`session/call/rethink.rs`）。落盘的是思考和回答两样，
//! 推给头的、下一次请求里的也是；只剩思考、没有回答的，思考不当成回答；打断、说了一半断了的照收到的算。

use super::*;
use crate::accumulate::{Delta, Kind};
use crate::event::{BlockSpan, Piece, TransientBody};

fn text(index: usize, text: &str) -> Delta {
    Delta::Text {
        index,
        text: text.to_string(),
    }
}

/// 照 2026-12-24 真的来过的一次：思考那一格收了，正文里先是还在想的，再是一个收尾标签，后面才是回答。
fn leaked(end: bool) -> Vec<Delta> {
    let mut deltas = vec![
        Delta::Start {
            index: 0,
            kind: Kind::Reasoning,
        },
        text(0, "他问的是哪一个？先列出来。"),
        Delta::End { index: 0 },
        Delta::Start {
            index: 1,
            kind: Kind::Text,
        },
        text(1, "一共两个。\n\n等等，还有一个没算。"),
        text(1, "再数一遍。\n</th"),
        text(1, "ink>\n\n一共三个。"),
    ];
    if end {
        deltas.push(Delta::End { index: 1 });
    }
    deltas
}

/// 日志里每条回复的块：思考 `r:`、正文 `t:`。
fn blocks(stage: &Stage) -> Vec<Vec<String>> {
    stage
        .log()
        .iter()
        .filter_map(|event| match &event.body {
            Body::MessageAssistant(reply) => Some(&reply.blocks),
            _ => None,
        })
        .map(|blocks| {
            blocks
                .iter()
                .map(|block| match block {
                    Block::Text(text) => format!("t:{}", text.text),
                    Block::Reasoning(thought) => format!("r:{}", thought.text),
                    other => panic!("没有这种块：{other:?}"),
                })
                .collect()
        })
        .collect()
}

/// 推给头的增量，照先后。
fn pushed(stage: &Stage) -> Vec<(usize, Piece)> {
    stage
        .stream()
        .into_iter()
        .filter_map(|item| match item {
            crate::testkit::Streamed::Transient(transient) => match &transient.body {
                TransientBody::ModelDelta(delta) => Some((delta.index, delta.piece.clone())),
                _ => None,
            },
            crate::testkit::Streamed::Event(_) => None,
        })
        .collect()
}

const THOUGHTS: [&str; 2] = [
    "r:他问的是哪一个？先列出来。",
    "r:一共两个。\n\n等等，还有一个没算。再数一遍。\n",
];

#[test]
fn the_rest_of_the_thinking_is_logged_as_thinking() {
    let mut stage = stage();
    stage.model([Line::streams(leaked(true))]);
    stage.say("有几个");
    assert_eq!(
        blocks(&stage),
        [vec![THOUGHTS[0], THOUGHTS[1], "t:\n\n一共三个。"]]
    );
    // 一次就说完了，没有再来；每一块各有各的起止。
    let calls = stage.model_calls();
    assert_eq!(calls.len(), 1);
    let spans: &Vec<BlockSpan> = calls[0].blocks.as_ref().expect("有起止");
    assert_eq!(spans.len(), 3);
}

#[test]
fn heads_are_told_the_moment_the_tag_arrives() {
    let mut stage = stage();
    stage.model([Line::streams(leaked(true))]);
    stage.say("有几个");
    let pieces: Vec<(usize, Piece)> = pushed(&stage)
        .into_iter()
        .skip_while(|(index, _)| *index == 0)
        .collect();
    let said = |text: &str| Piece::Text(text.to_string());
    assert_eq!(
        pieces,
        [
            (1, Piece::Start(Kind::Text)),
            (1, said("一共两个。\n\n等等，还有一个没算。")),
            (1, said("再数一遍。\n</th")),
            (1, Piece::Rethink("</th".len())),
            (1, Piece::End),
            (2, Piece::Start(Kind::Text)),
            (2, said("\n\n一共三个。")),
            (2, Piece::End),
        ]
    );
}

#[test]
fn an_opened_tag_is_shown_as_thinking_from_the_first_word() {
    let mut stage = stage();
    stage.model([Line::streams(vec![
        Delta::Start {
            index: 0,
            kind: Kind::Text,
        },
        text(0, "<think>"),
        text(0, "再数一遍。"),
        text(0, "</think>"),
        text(0, "一共三个。"),
        Delta::End { index: 0 },
    ])]);
    stage.say("有几个");
    assert_eq!(blocks(&stage), [vec!["r:再数一遍。", "t:一共三个。"]]);
    let said = |text: &str| Piece::Text(text.to_string());
    assert_eq!(
        pushed(&stage),
        [
            (0, Piece::Start(Kind::Reasoning)),
            (0, said("再数一遍。")),
            (0, Piece::End),
            (1, Piece::Start(Kind::Text)),
            (1, said("一共三个。")),
            (1, Piece::End),
        ]
    );
}

#[test]
fn leaked_thinking_with_no_answer_after_it_is_never_taken_for_the_answer() {
    let mut stage = stage();
    let mut only = leaked(false);
    only.pop();
    only.push(text(1, "ink>"));
    only.push(Delta::End { index: 1 });
    stage.model([Line::streams(only)]);
    stage.say("有几个");
    // 和供应商本来就只给了思考的一样算。
    assert_eq!(blocks(&stage), [THOUGHTS.to_vec()]);
}

#[test]
fn what_was_said_before_it_broke_is_told_apart_too() {
    let mut stage = stage();
    let broken = Line {
        raw: leaked(false),
        ..Line::fails(ErrorClass::Retryable, "断了")
    };
    stage.model([broken, Line::says("一共三个。")]);
    stage.say("有几个");
    assert_eq!(
        blocks(&stage)[0],
        [THOUGHTS[0], THOUGHTS[1], "t:\n\n一共三个。"]
    );
}
