//! 思考是不是摘要（施工 THS-1，`internal/blueprint/kernel/request.md`「累积器」）：标记跟着块走到拼好的回复，打断的也是；只给思考块、
//! 一块一次、在它的第一段字以前；没有字也没有私有数据的思考不因为它留下。

use super::*;

fn marked(index: usize) -> Delta {
    Delta::Summary { index }
}

fn thought(text: &str, summary: bool) -> Block {
    Block::Reasoning(Reasoning {
        text: text.to_string(),
        private: None,
        summary,
    })
}

/// 标过的那一块带着，没标的不带；流断在半截的一样。
#[test]
fn the_mark_stays_with_its_block() {
    let deltas = || {
        vec![
            start(0, Kind::Reasoning),
            marked(0),
            text(0, "**看目录**"),
            text(0, "\n\n用户想看目录。"),
            end(0),
            start(1, Kind::Reasoning),
            text(1, "**原样的**"),
        ]
    };
    let expected = [
        thought("**看目录**\n\n用户想看目录。", true),
        thought("**原样的**", false),
    ];
    assert_eq!(fed(deltas()).finish(reply()), expected);
    assert_eq!(fed(deltas()).cut_off(reply()), expected);
    let accumulator = fed(deltas());
    let marks: Vec<bool> = accumulator.so_far().map(|block| block.summary).collect();
    assert_eq!(marks, [true, false], "中途订阅补推的也分得清");
}

/// 标了、一个字都没来的：照空的思考算，不留；有私有数据的照旧留下。
#[test]
fn a_mark_alone_does_not_keep_an_empty_reasoning() {
    let blocks = fed(vec![
        start(0, Kind::Reasoning),
        marked(0),
        end(0),
        start(1, Kind::Reasoning),
        marked(1),
        Delta::Private {
            index: 1,
            private: signature(),
        },
        end(1),
    ])
    .finish(reply());
    assert_eq!(
        blocks,
        [Block::Reasoning(Reasoning {
            text: String::new(),
            private: Some(signature()),
            summary: true,
        })]
    );
}

/// 对不上的都按驱动的错拒掉。
#[test]
fn mismatched_marks_are_driver_errors() {
    let search = Kind::HostedTool {
        name: "web_search".to_string(),
    };
    let cases: Vec<(Vec<Delta>, &str)> = vec![
        (vec![], "这一块还没开始"),
        (vec![start(0, Kind::Text)], "只有思考分是不是摘要"),
        (vec![start(0, read())], "只有思考分是不是摘要"),
        (vec![start(0, search)], "只有思考分是不是摘要"),
        (
            vec![start(0, Kind::Reasoning), marked(0)],
            "摘要的标记来了两次",
        ),
        (
            vec![start(0, Kind::Reasoning), text(0, "想")],
            "摘要的标记要在字以前",
        ),
        (vec![start(0, Kind::Reasoning), end(0)], "这一块已经收全了"),
    ];
    for (before, why) in cases {
        let error = fed(before).apply(marked(0)).expect_err(why);
        assert_eq!(
            error.to_string(),
            format!("模型的增量对不上，第 0 块：{why}")
        );
    }
}
