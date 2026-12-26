//! 思考还没想完就被当成想完了（施工 THS-2，`projector/rethink.rs`）：思考中途来了标签、正文，后面接着想的，头上那一段思考重新
//! 打开；还在想的那一截从正文来的，认出来以后那一条换成思考。真的驱动解的流；流式的、翻页的、照推送拼出来的都一样（[`same`]）。

use miyu_drivers::openai_chat;
use miyu_kernel::session::Queued;
use miyu_kernel::testkit::{Line, Stage};
use miyu_view::{Body, Change, Entry};
use serde_json::{Value, json};

use crate::support::{live, of_kind, replayed, same, stage};

/// openai-chat 的一段流：每一项是一段 `delta`，照常说完。
fn sse(deltas: &[Value]) -> String {
    let mut out = String::new();
    for delta in deltas {
        let chunk = json!({"choices": [{"index": 0, "delta": delta, "finish_reason": null}]});
        out.push_str(&format!("data: {chunk}\n\n"));
    }
    out.push_str("data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n");
    out.push_str("data: [DONE]\n\n");
    out
}

fn line(deltas: &[Value]) -> Line {
    let mut decoder = openai_chat::Decoder::new();
    let mut out = decoder.feed(sse(deltas).as_bytes());
    let ending = decoder.finish();
    assert!(ending.error.is_none(), "流照常说完：{:?}", ending.error);
    out.extend(ending.deltas);
    Line::streams(out)
}

fn run(deltas: &[Value]) -> Stage {
    let mut stage = stage();
    stage.model([line(deltas)]);
    stage.say("有几个");
    stage
}

fn think(text: &str) -> Value {
    json!({"reasoning_content": text})
}

fn say(text: &str) -> Value {
    json!({"content": text})
}

/// 思考、正文各是什么字、开没开着，照先后。
fn shown(entries: &[Entry]) -> Vec<(&'static str, String, bool)> {
    entries
        .iter()
        .filter_map(|entry| match &entry.body {
            Body::Thought(thought) => Some(("thought", thought.text.clone(), thought.open)),
            Body::Reply(reply) => Some(("reply", reply.text.clone(), reply.open)),
            _ => None,
        })
        .collect()
}

/// 头手里一步步的样子：每收到一次推送看一眼，一样的只记一次。
fn frames(stage: &Stage) -> Vec<Vec<(&'static str, String, bool)>> {
    let (_, changes) = live(stage);
    let mut frames: Vec<_> = (1..=changes.len())
        .map(|n| shown(&replayed(&changes[..n])))
        .collect();
    frames.dedup();
    frames
}

fn whole(kind: &'static str, text: &str) -> (&'static str, String, bool) {
    (kind, text.to_string(), false)
}

#[test]
fn a_tag_inside_the_thinking_changes_nothing() {
    for tag in ["<think>", "</think>"] {
        let stage = run(&[think("先想。"), think(tag), think("还在想。"), say("好。")]);
        let text = format!("先想。{tag}还在想。");
        assert_eq!(
            shown(&same(&stage)),
            [whole("thought", &text), whole("reply", "好。")]
        );
        for frame in frames(&stage) {
            for (kind, so_far, open) in frame {
                assert!(
                    open || kind == "reply" || so_far == text,
                    "还没想完：{so_far}"
                );
            }
        }
    }
}

#[test]
fn thinking_that_goes_on_after_the_answer_began_opens_again() {
    // 标签漏进正文、思考那一格接着来（GPT 排查时造的那一段）；正文真的先开了口的也一样。
    for (between, answer) in [("<think>", "好。"), ("嗯，", "嗯，好。")] {
        let stage = run(&[
            think("先想。"),
            say(between),
            think("还在想。"),
            say("好。"),
        ]);
        assert_eq!(
            shown(&same(&stage)),
            [whole("thought", "先想。还在想。"), whole("reply", answer)]
        );
        let going_on = frames(&stage)
            .into_iter()
            .filter(|frame| {
                frame
                    .iter()
                    .any(|(kind, text, _)| *kind == "thought" && text == "先想。还在想。")
            })
            .collect::<Vec<_>>();
        let first = going_on.first().expect("接着想的字来过");
        assert!(
            first
                .iter()
                .any(|(kind, _, open)| *kind == "thought" && *open),
            "接着想的时候开着：{first:?}"
        );
        assert!(
            !first
                .iter()
                .any(|(kind, _, open)| *kind == "reply" && *open),
            "那时候正文没在写：{first:?}"
        );
    }
}

#[test]
fn thinking_that_leaked_into_the_answer_turns_back_into_thinking() {
    let stage = run(&[
        think("他问的是哪一个？"),
        say("一共两个。\n\n等等，还有一个。"),
        say("\n</think>"),
        say("\n\n一共三个。"),
    ]);
    let entries = same(&stage);
    assert_eq!(
        shown(&entries),
        [
            whole("thought", "他问的是哪一个？"),
            whole("thought", "一共两个。\n\n等等，还有一个。\n"),
            whole("reply", "\n\n一共三个。"),
        ]
    );
    // 记在同一段里，不是两段。
    assert_eq!(of_kind(&entries, "group").len(), 1);
    // 标签一到就换，不等说完；收尾标签在哪一帧里都看不到。
    let frames = frames(&stage);
    let turned = frames
        .iter()
        .position(|frame| frame.iter().filter(|(kind, ..)| *kind == "thought").count() == 2)
        .expect("换成了思考");
    assert!(
        !frames[turned].iter().any(|(kind, ..)| *kind == "reply"),
        "换的那一刻没有正文：{:?}",
        frames[turned]
    );
    assert!(
        frames
            .iter()
            .flatten()
            .all(|(_, text, _)| !text.contains("</think>"))
    );
}

#[test]
fn thinking_opened_again_in_the_answer_never_looks_like_an_answer() {
    // 思考收了，正文里又开了一段：从第一个字起就是思考，不等收尾标签。
    let stage = run(&[
        think("先想。"),
        say("<think>"),
        say("还得再想想。"),
        say("</think>"),
        say("好。"),
    ]);
    assert_eq!(
        shown(&same(&stage)),
        [
            whole("thought", "先想。"),
            whole("thought", "还得再想想。"),
            whole("reply", "好。")
        ]
    );
    for (kind, text, _) in frames(&stage).into_iter().flatten() {
        assert!(kind == "thought" || text == "好。", "{kind}：{text}");
    }
}

#[test]
fn leaked_thinking_with_no_thinking_before_it_gets_a_section_of_its_own() {
    // Responses 那一次就是这样：没有单独的思考，整段从正文来。
    let stage = run(&[say("先数一遍。"), say("\n</think>"), say("一共三个。")]);
    let entries = same(&stage);
    assert_eq!(
        shown(&entries),
        [
            whole("thought", "先数一遍。\n"),
            whole("reply", "一共三个。")
        ]
    );
    let kinds: Vec<bool> = entries
        .iter()
        .filter_map(|entry| match entry.body {
            Body::Group(_) => Some(true),
            Body::Thought(_) => Some(false),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, [true, false], "段排在它的思考前面");
}

#[test]
fn a_tag_cut_in_two_leaves_nothing_behind() {
    let stage = run(&[think("想。"), say("再想。</thi"), say("nk>好。")]);
    assert_eq!(
        shown(&same(&stage)),
        [
            whole("thought", "想。"),
            whole("thought", "再想。"),
            whole("reply", "好。")
        ]
    );
    let stage = run(&[think("想。"), say("</thi"), say("nk>好。")]);
    assert_eq!(
        shown(&same(&stage)),
        [whole("thought", "想。"), whole("reply", "好。")]
    );
}

#[test]
fn an_ordinary_answer_is_drawn_as_before() {
    let stage = run(&[think("想。"), think("想完了。"), say("一共"), say("三个。")]);
    assert_eq!(
        shown(&same(&stage)),
        [
            whole("thought", "想。想完了。"),
            whole("reply", "一共三个。")
        ]
    );
    assert!(!live(&stage).1.iter().any(|change| matches!(
        change,
        Change::Update { entry, .. } if matches!(&entry.body, Body::Thought(t) if t.open && t.text == "想。想完了。")
    )));
}

#[test]
fn stopping_while_it_is_still_thinking_closes_everything() {
    for deltas in [
        vec![think("想。"), say("<think>"), think("还在想。")],
        vec![think("想。"), say("再想。\n</think>")],
        vec![think("想。"), say("再想。\n</think>"), say("一共")],
    ] {
        let mut stage = stage();
        stage.model([Line {
            hold: true,
            ..line(&deltas)
        }]);
        stage.say("有几个");
        stage.interrupt(Queued::Send);
        let entries = same(&stage);
        assert!(shown(&entries).iter().all(|(.., open)| !open), "{deltas:?}");
        assert!(!of_kind(&entries, "thought").is_empty(), "想过的留着");
    }
}
