//! 撤到最近一句的回应（施工 UN-2）：`said` 是跟着撤的那几句的全文，一句一行；`turns` 是 1；压缩只数撤掉的那一截里的；
//! 恢复的照撤销那一条写；接着撤整轮的 `said` 是开这一轮那一句的全文。

use std::fs;
use std::path::Path;

use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::{
    Body, EndReason, Event, MessageUser, TurnEnded, TurnReverted, TurnStarted,
};
use miyu_kernel::id::{Seq, TurnId};
use miyu_kernel::origin::{By, Person};
use miyu_kernel::time::Timestamp;

use super::super::{Sources, report};
use super::compaction;
use crate::test_support::temp_root;

/// 第 `seq` 条，回合编号是 `turn`（0 是不带）。
fn event(seq: u64, turn: u64, by: By, body: Body) -> Event {
    Event {
        seq: Seq::new(seq).expect("序号合写法"),
        at: Timestamp::from_unix_millis(0).expect("在范围里"),
        turn: Seq::new(turn).map(TurnId::new),
        by,
        cause: None,
        body,
    }
}

/// 人说的一句。
fn said(seq: u64, turn: u64, text: &str) -> Event {
    let body = Body::MessageUser(Box::new(MessageUser {
        blocks: vec![Block::Text(Text {
            text: text.to_string(),
        })],
        venue: None,
        command: None,
        shell: false,
    }));
    event(seq, turn, By::Person(Person::default()), body)
}

/// 占位的一条：回答、请求这些回应不读的。
fn filler(seq: u64, turn: u64) -> Event {
    let body = Body::TurnEnded(TurnEnded {
        reason: EndReason::Completed,
    });
    event(seq, turn, By::Kernel, body)
}

/// 回合 3 从 `from` 起撤，跟着撤 5、6 两句。
fn cut() -> TurnReverted {
    TurnReverted {
        turns: vec![TurnId::new(Seq::new(3).expect("合写法"))],
        from: Seq::new(7),
        messages: [5, 6].iter().filter_map(|n| Seq::new(*n)).collect(),
    }
}

/// 写成一段日志。
fn write(dir: &Path, log: &[Event]) {
    fs::create_dir_all(dir).expect("建目录");
    let text: String = log.iter().map(|event| event.to_line() + "\n").collect();
    fs::write(dir.join(format!("{:012}.jsonl", 1)), text).expect("写段");
}

/// 回应写成 JSON。
fn reply(dir: &Path, seq: u64) -> serde_json::Value {
    let sources = Sources {
        log: dir.to_path_buf(),
    };
    serde_json::to_value(report(&sources, &[seq])).expect("写得成 JSON")
}

#[test]
fn undoing_back_to_the_words_said_mid_turn_puts_their_whole_text_back() {
    let (_root, temp) = temp_root("undo-point");
    let dir = temp.as_path().join("log");
    let whole = TurnReverted::whole(vec![TurnId::new(Seq::new(3).expect("合写法"))]);
    let opened = TurnStarted {
        trigger: Seq::new(2),
        triggers: Vec::new(),
        cwd: None,
        dirs: Vec::new(),
        tail: None,
    };
    let log = [
        filler(1, 0),
        said(2, 0, "  看看\n第二行  "),
        event(3, 3, By::Kernel, Body::TurnStarted(Box::new(opened))),
        compaction(4, 3),
        said(5, 3, "再看看 b\n还有一行"),
        said(6, 3, "还有 c"),
        compaction(7, 3),
        filler(8, 3),
        event(
            9,
            0,
            By::Person(Person::default()),
            Body::TurnReverted(cut()),
        ),
        event(
            10,
            0,
            By::Person(Person::default()),
            Body::TurnUnreverted(cut().undone()),
        ),
        event(
            11,
            0,
            By::Person(Person::default()),
            Body::TurnReverted(cut()),
        ),
        event(
            12,
            0,
            By::Person(Person::default()),
            Body::TurnReverted(whole),
        ),
    ];
    write(&dir, &log);
    let partial = reply(&dir, 9);
    assert_eq!(partial["turns"], 1);
    assert_eq!(
        partial["said"], "再看看 b\n还有一行\n还有 c",
        "一起带上的两句一句一行，全文：{partial}"
    );
    assert_eq!(
        partial["compactions"], 1,
        "只数撤掉的那一截里的压缩：{partial}"
    );
    let restored = reply(&dir, 10);
    assert_eq!(restored["said"], partial["said"], "恢复的照撤销那一条写");
    assert!(restored.get("compactions").is_none(), "{restored}");
    let whole = reply(&dir, 12);
    assert_eq!(
        whole["said"], "看看\n第二行",
        "撤整轮的是开这一轮那一句的全文：{whole}"
    );
    assert_eq!(
        whole["compactions"], 1,
        "那一截里的压缩上一次撤销已经数过：{whole}"
    );
}
