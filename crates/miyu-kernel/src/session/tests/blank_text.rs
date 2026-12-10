//! 只有空白的正文（施工 BT-1，`internal/blueprint/kernel/session.md`「收回复」第 2 条、第 3 条第 3 款）：正文块攒着前导空白，
//! 出了第一个不是空白的字才连同攒下的一起推给头；到收尾都是空白的不推、不落盘，整条回复只剩它的算空回复；中途订阅补推的
//! 也不带它。思考、工具调用照旧。

use super::executor::*;
use super::*;
use crate::accumulate::{Delta, Kind};
use crate::event::{ErrorClass, Piece, TransientBody};

fn start(index: usize, kind: Kind) -> Delta {
    Delta::Start { index, kind }
}

fn text(index: usize, text: &str) -> Delta {
    Delta::Text {
        index,
        text: text.to_string(),
    }
}

/// 一步交出的动作里推给头的增量：第几块、哪一段。
fn pushed(actions: &[Action]) -> Vec<(usize, Piece)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::PushTransient(transient) => match &transient.body {
                TransientBody::ModelDelta(delta) => Some((delta.index, delta.piece.clone())),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// 请求 5 号发出去了，交进这几段增量，交回推给头的。
fn streamed(session: &mut Session, deltas: Vec<Delta>) -> Vec<(usize, Piece)> {
    session.handle(sent(5));
    deltas
        .into_iter()
        .flat_map(|d| pushed(&session.handle(delta(5, 41, d))))
        .collect()
}

#[test]
fn blank_text_is_held_until_its_first_visible_character() {
    let mut session = asking();
    let pieces = streamed(
        &mut session,
        vec![
            start(0, Kind::Text),
            text(0, "\n\n"),
            text(0, " "),
            text(0, "你好"),
            text(0, "\n"),
            Delta::End { index: 0 },
        ],
    );
    assert_eq!(
        pieces,
        [
            (0, Piece::Start(Kind::Text)),
            (0, Piece::Text("\n\n 你好".to_string())),
            (0, Piece::Text("\n".to_string())),
            (0, Piece::End),
        ],
        "攒下的空白连同第一个字一起推，之后照收到的推"
    );
    let actions = session.handle(ended(5));
    let Body::MessageAssistant(reply) = &appended_events(&actions)[0].body else {
        panic!("先是回复：{actions:?}");
    };
    assert_eq!(
        reply.blocks,
        [Block::Text(Text {
            text: "\n\n 你好\n".to_string()
        })],
        "落盘的就是推过的字接起来"
    );
}

#[test]
fn a_reply_of_only_blank_text_is_an_empty_reply() {
    let mut session = asking();
    let pieces = streamed(&mut session, words(0, " \n\t\u{3000}"));
    assert!(pieces.is_empty(), "一段都不推：{pieces:?}");
    let events = appended_events(&session.handle(ended(5)));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event.body, Body::MessageAssistant(_))),
        "不落回复：{events:#?}"
    );
    let called = events
        .iter()
        .find(|event| matches!(event.body, Body::ModelCalled(_)))
        .map(called_of)
        .expect("记了一条 model.called");
    assert_eq!(
        called.error.as_ref().map(|error| &error.class),
        Some(&ErrorClass::EmptyReply)
    );
}

#[test]
fn blank_reasoning_and_tool_calls_are_pushed_as_before() {
    let mut session = asking();
    let read = Kind::ToolCall {
        name: "read".to_string(),
    };
    let pieces = streamed(
        &mut session,
        vec![
            start(0, Kind::Reasoning),
            text(0, "\n"),
            start(1, read.clone()),
            text(1, " "),
        ],
    );
    assert_eq!(
        pieces,
        [
            (0, Piece::Start(Kind::Reasoning)),
            (0, Piece::Text("\n".to_string())),
            (1, Piece::Start(read)),
            (1, Piece::Text(" ".to_string())),
        ]
    );
}

#[test]
fn blank_text_is_left_out_of_the_blocks_streamed_so_far() {
    let mut session = asking();
    let read = Kind::ToolCall {
        name: "read".to_string(),
    };
    let pieces = streamed(
        &mut session,
        vec![
            start(0, Kind::Text),
            text(0, "\n\n"),
            Delta::End { index: 0 },
            start(1, read.clone()),
            text(1, "{}"),
        ],
    );
    let live = vec![(1, Piece::Start(read)), (1, Piece::Text("{}".to_string()))];
    assert_eq!(pieces, live, "实时推的不带空白正文，后面的块照流里的编号");
    let replayed: Vec<(usize, Piece)> = session
        .streaming(at(50))
        .iter()
        .filter_map(|transient| match &transient.body {
            TransientBody::ModelDelta(delta) => Some((delta.index, delta.piece.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(replayed, live, "中途订阅补推的和实时推的一样");
}
