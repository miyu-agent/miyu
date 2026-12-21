//! 不再回传的思考（施工 AN-1）：记下的 `seen` 只往前走；序号不大于它的回复里这一家的思考去掉私有数据，别家的、更晚的照留；
//! 压缩、撤销都不动它；截出来的那一份、载入时照 `note` 过的那一份一样。

use super::Dropped;
use crate::block::{Block, Private, Reasoning, Text};
use crate::event::{Body, Event};
use crate::history::History;
use crate::id::{DriverFamily, Seq, TurnId};
use crate::origin::By;
use crate::raw::RawJson;
use crate::time::Timestamp;

fn seq(n: u64) -> Seq {
    Seq::new(n).unwrap()
}

fn event(n: u64, body: Body) -> Event {
    Event {
        seq: seq(n),
        at: Timestamp::parse("2026-12-17T07:00:00.000Z").unwrap(),
        turn: Some(TurnId::new(seq(1))),
        by: By::Kernel,
        cause: None,
        body,
    }
}

/// 第 `n` 条：照到第 `seen` 条的请求出了错，驱动家族 `driver` 的思考被拒、记下了。
fn dropped(n: u64, seen: u64, driver: &str) -> Event {
    let body = serde_json::json!({
        "seen": seen,
        "messages": 3,
        "result": "error",
        "thinking_dropped": {"driver": driver, "blocks": 1},
    });
    event(
        n,
        Body::ModelCalled(Box::new(serde_json::from_value(body).unwrap())),
    )
}

/// 一块思考，私有数据是驱动家族 `driver` 的。
fn thought(driver: &str) -> Block {
    Block::Reasoning(Reasoning {
        text: "想一想。".to_string(),
        private: Some(Private {
            driver: DriverFamily::parse(driver).unwrap(),
            data: RawJson::of(&serde_json::json!({"signature": "S"})).unwrap(),
        }),
        summary: false,
    })
}

/// 去掉了私有数据的同一块思考。
fn bare() -> Block {
    Block::Reasoning(Reasoning {
        text: "想一想。".to_string(),
        private: None,
        summary: false,
    })
}

fn reply() -> Vec<Block> {
    vec![
        thought("anthropic"),
        thought("openai-responses"),
        Block::Text(Text::new("好。".to_string())),
    ]
}

#[test]
fn thinking_up_to_the_recorded_point_loses_only_that_family_s_private_data() {
    let mut table = Dropped::default();
    assert_eq!(table.replayable(seq(3), reply()), reply(), "没记过的原样");
    table.note(&dropped(8, 6, "anthropic"));
    let stripped = vec![
        bare(),
        thought("openai-responses"),
        Block::Text(Text::new("好。".to_string())),
    ];
    assert_eq!(table.replayable(seq(3), reply()), stripped, "别家的照留");
    assert_eq!(
        table.replayable(seq(6), reply()),
        stripped,
        "正好是那一条的也去掉"
    );
    assert_eq!(table.replayable(seq(7), reply()), reply(), "更晚的照留");
}

#[test]
fn the_recorded_point_only_moves_forward() {
    let mut table = Dropped::default();
    table.note(&dropped(20, 18, "anthropic"));
    table.note(&dropped(30, 9, "anthropic"));
    assert_eq!(table.replayable(seq(15), reply())[0], bare(), "不往回挪");
}

#[test]
fn compaction_undo_and_cuts_keep_it() {
    let mut history = History::default();
    history.append(dropped(8, 6, "anthropic"));
    let reverted: crate::event::TurnReverted =
        serde_json::from_value(serde_json::json!({"turns": [1]})).unwrap();
    history.append(event(9, Body::TurnReverted(reverted)));
    assert_eq!(
        history.replayable(seq(3), reply())[0],
        bare(),
        "撤掉记下它的那一轮也不放回去"
    );
    for cut in [history.after(seq(8)), history.until(seq(2))] {
        assert_eq!(cut.replayable(seq(3), reply())[0], bare(), "截出来的一样");
    }
    let mut loaded = History::default();
    loaded.note(&dropped(8, 6, "anthropic"));
    assert_eq!(
        loaded.replayable(seq(3), reply())[0],
        bare(),
        "载入时照 note 过的一样"
    );
    let mut rebuilt = History::default();
    rebuilt.jobs_from(&history);
    assert_eq!(
        rebuilt.replayable(seq(3), reply())[0],
        bare(),
        "撤掉压缩换的那一份一样"
    );
}

/// 思考是不是摘要只给头看（施工 THS-1）：交去组装的一律去掉，字和私有数据照留。
#[test]
fn whether_a_thought_is_a_summary_never_reaches_the_request() {
    let marked: Vec<Block> = reply()
        .into_iter()
        .map(|block| match block {
            Block::Reasoning(thought) => Block::Reasoning(Reasoning {
                summary: true,
                ..thought
            }),
            other => other,
        })
        .collect();
    assert_ne!(marked, reply());
    assert_eq!(History::default().replayable(seq(3), marked), reply());
}
