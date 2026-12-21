//! 正在流的块（施工 9-8 八补，`protocol.md`「补发」第 4 条）：中途订阅的头要的那一份，照原来的形状拼好。

use super::executor::*;
use super::*;
use crate::accumulate::{Delta, Kind};
use crate::event::{Piece, TransientBody};

/// 正在流的块（施工 9-8 八补）：还没发出去的没有；到目前为止的每块照原来的形状（`start`、拼好的字、收全了的 `end`），
/// 工具调用带名字，和推过的同一个 `turn`、`by`、`cause`；说完了的没有。
#[test]
fn the_blocks_streamed_so_far_are_rebuilt_for_a_late_subscriber() {
    let mut session = asking();
    assert!(session.streaming(at(50)).is_empty(), "还没发出去");
    session.handle(sent(5));
    assert!(session.streaming(at(50)).is_empty(), "一段都还没来");
    for piece in words(0, "你好") {
        session.handle(delta(5, 41, piece));
    }
    session.handle(delta(
        5,
        42,
        Delta::Start {
            index: 1,
            kind: Kind::ToolCall {
                name: "read".to_string(),
            },
        },
    ));
    session.handle(delta(
        5,
        42,
        Delta::Text {
            index: 1,
            text: "{\"pa".to_string(),
        },
    ));
    session.handle(delta(
        5,
        43,
        Delta::Text {
            index: 1,
            text: "th\"".to_string(),
        },
    ));
    let streaming = session.streaming(at(50));
    let pieces: Vec<(usize, Piece)> = streaming
        .iter()
        .map(|transient| {
            assert_eq!(transient.at, at(50));
            assert_eq!(transient.turn, Some(turn3()));
            assert_eq!(transient.by, By::Model(deepseek()));
            assert_eq!(transient.cause, Some(id(1)));
            let TransientBody::ModelDelta(body) = &transient.body else {
                panic!("应该是 model.delta：{transient:?}");
            };
            assert_eq!(body.seen, seq(5));
            (body.index, body.piece.clone())
        })
        .collect();
    assert_eq!(
        pieces,
        [
            (0, Piece::Start(Kind::Text)),
            (0, Piece::Text("你好".to_string())),
            (0, Piece::End),
            (
                1,
                Piece::Start(Kind::ToolCall {
                    name: "read".to_string()
                })
            ),
            (1, Piece::Text("{\"path\"".to_string())),
        ]
    );
    session.handle(delta(5, 44, Delta::End { index: 1 }));
    session.handle(ended(5));
    assert!(session.streaming(at(51)).is_empty(), "说完了没有在流的");
}

/// 思考的摘要标记（施工 THS-1）：实时推的在第一段字以前；中途订阅的补推一样带着、一样在字以前；原样的思考不带。
#[test]
fn a_late_subscriber_gets_the_summary_mark_before_the_words() {
    let mut session = asking();
    session.handle(sent(5));
    let start = |index| Delta::Start {
        index,
        kind: Kind::Reasoning,
    };
    let text = |index, text: &str| Delta::Text {
        index,
        text: text.to_string(),
    };
    let mut pushed = Vec::new();
    for piece in [
        start(0),
        Delta::Summary { index: 0 },
        text(0, "**看"),
        text(0, "目录**"),
        start(1),
        text(1, "**原样的**"),
    ] {
        for action in session.handle(delta(5, 41, piece)) {
            if let Action::PushTransient(transient) = action
                && let TransientBody::ModelDelta(body) = transient.body
            {
                pushed.push((body.index, body.piece));
            }
        }
    }
    let said = |text: &str| Piece::Text(text.to_string());
    assert_eq!(
        pushed,
        [
            (0, Piece::Start(Kind::Reasoning)),
            (0, Piece::Summary),
            (0, said("**看")),
            (0, said("目录**")),
            (1, Piece::Start(Kind::Reasoning)),
            (1, said("**原样的**")),
        ]
    );
    let replayed: Vec<(usize, Piece)> = session
        .streaming(at(50))
        .into_iter()
        .filter_map(|transient| match transient.body {
            TransientBody::ModelDelta(body) => Some((body.index, body.piece)),
            _ => None,
        })
        .collect();
    assert_eq!(
        replayed,
        [
            (0, Piece::Start(Kind::Reasoning)),
            (0, Piece::Summary),
            (0, said("**看目录**")),
            (1, Piece::Start(Kind::Reasoning)),
            (1, said("**原样的**")),
        ]
    );
}
