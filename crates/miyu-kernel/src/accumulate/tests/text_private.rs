//! 正文块的私有数据（施工 ME-2）：Responses 接口 assistant 消息的 `phase` 这样带进正文块，一块至多一份；空的正文照旧不要，
//! 只有空白的照旧留给会话去掉（施工 BT-1）。

use super::*;

fn phase(value: &str) -> Private {
    private(&format!(
        r#"{{"driver":"openai-responses","data":{{"phase":"{value}"}}}}"#
    ))
}

fn said(text: &str, private: Option<Private>) -> Block {
    Block::Text(Text {
        text: text.to_string(),
        private,
    })
}

/// 正文块收下私有数据，拼出来带着它；没给的照旧没有。
#[test]
fn a_text_block_keeps_its_private_data() {
    let deltas = || {
        vec![
            start(0, Kind::Text),
            Delta::Private {
                index: 0,
                private: phase("commentary"),
            },
            text(0, "我看一下。"),
            end(0),
            start(1, read()),
            text(1, "{}"),
            end(1),
            start(2, Kind::Text),
            text(2, "好了。"),
            end(2),
        ]
    };
    let expected = vec![
        said("我看一下。", Some(phase("commentary"))),
        Block::ToolCall(ToolCall {
            call_id: call(1),
            name: "read".to_string(),
            args: "{}".to_string(),
            private: None,
        }),
        said("好了。", None),
    ];
    assert_eq!(fed(deltas()).finish(reply()), expected);
    assert_eq!(fed(deltas()).cut_off(reply()), expected);
}

/// 私有数据可以在字的后面来（只在项完了时给 `phase` 的网关）；一块来两次照旧拒。
#[test]
fn private_data_on_text_may_come_late_but_only_once() {
    let late = fed(vec![
        start(0, Kind::Text),
        text(0, "结论。"),
        Delta::Private {
            index: 0,
            private: phase("final_answer"),
        },
        end(0),
    ]);
    assert_eq!(
        late.finish(reply()),
        vec![said("结论。", Some(phase("final_answer")))]
    );
    let mut twice = fed(vec![
        start(0, Kind::Text),
        Delta::Private {
            index: 0,
            private: phase("commentary"),
        },
    ]);
    let error = twice
        .apply(Delta::Private {
            index: 0,
            private: phase("commentary"),
        })
        .unwrap_err();
    assert!(error.why.contains("来了两次"), "{error}");
}

/// 带私有数据的空正文照旧不要；只有空白的照旧留着，交给会话照 BT-1 去掉。
#[test]
fn an_empty_text_with_private_data_is_still_dropped() {
    let blocks = fed(vec![
        start(0, Kind::Text),
        Delta::Private {
            index: 0,
            private: phase("commentary"),
        },
        end(0),
        start(1, Kind::Text),
        Delta::Private {
            index: 1,
            private: phase("commentary"),
        },
        text(1, "\n\n"),
        end(1),
    ])
    .finish(reply());
    assert_eq!(blocks, vec![said("\n\n", Some(phase("commentary")))]);
}
