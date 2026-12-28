//! 混合压缩的几截怎么拼、怎么照记下的拆回来（施工 CT-5）。整轮跑的在 `miyu-assemble` 的 `tests/outline.rs`：那里有出厂的写法。

use super::*;

fn listed(upto: u64, text: &str) -> Listed {
    Listed {
        upto: Seq::new(upto).expect("合法的序号"),
        text: text.to_string(),
    }
}

/// 不认摘要的头一行。
fn any(_: &Listed) -> bool {
    true
}

fn sheet(early: Option<&str>, turns: &[&str], current: Option<&str>) -> Sheet {
    Sheet {
        early: early.map(|text| listed(4, text)),
        turns: (5..)
            .zip(turns)
            .map(|(upto, text)| listed(upto, text))
            .collect(),
        current: current.map(|text| listed(9, text)),
    }
}

#[test]
fn what_was_put_together_comes_apart_the_same() {
    for whole in [
        sheet(None, &["一轮\n"], None),
        sheet(Some("摘要\n"), &["一轮\n", "两轮\n"], Some("这一轮\n")),
        sheet(Some("摘要\n"), &[], None),
    ] {
        let (text, outline) = whole.compose();
        let apart = Sheet::split(&text, &outline, any).expect("拆得开");
        assert_eq!(apart.compose(), (text, outline));
        assert_eq!(apart.turns, whole.turns);
    }
}

/// 那一轮接着干的几段排在它的摘要后面（施工 CT-6）；以前的版本把摘要拼在最后的，照样拆得对。
#[test]
fn what_came_after_the_running_summary_stays_after_it() {
    let mut going = sheet(None, &["以前\n", "接着干\n"], None);
    going.current = Some(listed(5, "摘要\n"));
    let (text, outline) = going.compose();
    assert_eq!(text, "以前\n摘要\n接着干\n");
    let heads = |current: &Listed| current.text == "摘要\n";
    for whole in ["以前\n摘要\n接着干\n", "以前\n接着干\n摘要\n"] {
        let apart = Sheet::split(whole, &outline, heads).expect("拆得开");
        assert_eq!(apart.turns, going.turns);
        assert_eq!(apart.compose().0, text, "以后照先后写");
    }
}

#[test]
fn a_record_that_does_not_match_the_words_is_not_trusted() {
    let (text, outline) = sheet(Some("摘要\n"), &["一轮\n"], None).compose();
    // 多了、少了、切在一个字中间的，都当整份摘要用。
    assert!(Sheet::split(&format!("{text}多的"), &outline, any).is_none());
    assert!(Sheet::split(&text[..text.len() - 1], &outline, any).is_none());
    let mut odd = outline;
    if let Some(early) = &mut odd.early {
        early.bytes = 1;
    }
    assert!(Sheet::split(&text, &odd, any).is_none());
}

#[test]
fn trimming_keeps_whole_turns_from_the_end() {
    let mut long = sheet(Some("摘要"), &["aaaa", "bbb", "cc"], None);
    long.keep_last(5);
    assert_eq!(long.turns, [listed(6, "bbb"), listed(7, "cc")]);
    // 最后一轮自己就放不下的，一轮都不留：不跳过它留更早的。
    long.keep_last(1);
    assert!(long.turns.is_empty());
}
