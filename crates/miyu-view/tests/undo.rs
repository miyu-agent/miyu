//! 撤销、恢复：撤掉的几轮藏起来、编号不删，另起一条撤销说明；恢复时显示回来，那一条说明藏起（施工 9-8 上）。

use miyu_kernel::testkit::{Line, Play};
use miyu_view::Change;

use crate::support::*;

#[test]
fn undo_hides_the_turn_and_redo_shows_it_again() {
    let mut stage = stage();
    stage.model([Line::says("one"), Line::says("two")]);
    stage.say("first\nmore");
    stage.say("second line\nmore");
    let second = stage.turns()[1];
    stage.revert(second);
    let entries = same(&stage);
    let hidden: Vec<String> = entries
        .iter()
        .filter(|e| e.hidden)
        .map(|e| json(e)["kind"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(hidden, ["user", "reply", "end"], "{entries:#?}");
    let notice = json(entries.last().expect("有条目"));
    assert_eq!(notice["what"], "reverted");
    assert_eq!(notice["said"], "second line", "撤掉的第一句的头一行");
    stage.unrevert();
    let entries = same(&stage);
    let hidden: Vec<String> = entries
        .iter()
        .filter(|e| e.hidden)
        .map(|e| json(e)["what"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(hidden, ["reverted"], "恢复了，只藏起那一条说明");
    let (_, changes) = live(&stage);
    assert!(
        changes
            .iter()
            .any(|c| matches!(c, Change::Hidden { hidden: false, .. }))
    );
}

#[test]
fn words_from_elsewhere_stay_when_their_turn_is_undone() {
    let mut stage = stage();
    stage.model([Line::says("one")]);
    stage.harness_says("claude", "from claude");
    let turn = stage.turns()[0];
    stage.revert(turn);
    let entries = same(&stage);
    let user = of_kind(&entries, "user")[0];
    assert!(json(user)["from"].is_object(), "{user:?}");
    assert!(!user.hidden, "别处来的话撤销不带走它");
}

/// 撤到最近一句（施工 UN-2）：只藏那一句和听到它以后的回答、收尾；开头那句、调工具那一步留着。再撤整轮全藏；恢复整轮时那一句
/// 照旧藏着，再恢复才回来。
#[test]
fn undo_back_to_the_words_said_mid_turn_hides_only_the_cut() {
    let mut stage = stage();
    stage.model([
        Line::calls("我读一下。", &[("read", r#"{"path":"a"}"#)]),
        Line::says("好了。"),
    ]);
    stage.tools([Play::done("A").held()]);
    stage.say("看看");
    stage.say("再看看 b\n第二行");
    let running = stage.ran().last().expect("调了工具").0;
    stage.release_tool(running);
    stage.undo();
    let hidden = |entries: &[miyu_view::Entry]| -> Vec<String> {
        entries
            .iter()
            .filter(|e| e.hidden)
            .map(|e| {
                let entry = json(e);
                let kind = entry["kind"].as_str().unwrap_or_default().to_string();
                match entry["text"].as_str() {
                    Some(text) if kind == "user" => format!("user:{text}"),
                    _ => kind,
                }
            })
            .collect()
    };
    let entries = same(&stage);
    assert_eq!(
        hidden(&entries),
        ["user:再看看 b\n第二行", "reply", "end"],
        "{entries:#?}"
    );
    let notice = json(entries.last().expect("有条目"));
    assert_eq!(notice["said"], "再看看 b", "撤掉的那一句的头一行");
    let turn = stage.turns()[0];
    stage.revert(turn);
    assert!(
        same(&stage)
            .iter()
            .filter(|e| json(e)["kind"] != "notice")
            .all(|e| e.hidden),
        "整轮撤了"
    );
    stage.unrevert();
    let entries = same(&stage);
    let after: Vec<String> = hidden(&entries)
        .into_iter()
        .filter(|kind| kind != "notice")
        .collect();
    assert_eq!(
        after,
        ["user:再看看 b\n第二行", "reply", "end"],
        "那一截照旧藏着"
    );
    stage.unrevert();
    let entries = same(&stage);
    assert!(
        entries
            .iter()
            .filter(|e| json(e)["kind"] != "notice")
            .all(|e| !e.hidden),
        "{entries:#?}"
    );
}
