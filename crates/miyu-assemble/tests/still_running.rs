//! 父会话派出去三个子代理，回报先后到（施工 SA-1，#91）：由真内核照剧本跑、出厂的组装渲染，零模型请求。每份回报开的那一轮，
//! 最后一块是那份回报，末尾写着那一刻别的子代理里还有谁在跑：第一份写另外两个，第二份写剩下的一个，最后一份写没有别的在跑。
//! 五条性质照查（之后的请求照原样带着前面的回报，是前一次的前缀延伸）。快照里没有那几份字的会话（以前造的）照同一份剧本，
//! 每份回报和原来逐字节一样，只少末尾那一句。

use crate::support::{check, policy, sent, stage_with};
use miyu_kernel::block::{Block, Text};
use miyu_kernel::event::ChildReason;
use miyu_kernel::request::Message;
use miyu_kernel::session::Policy;
use miyu_kernel::testkit::{Line, Play, Stage};

/// 三个子代理的会话。
const CHILDREN: [&str; 3] = [
    "01a0d78c-ca52-7d19-8b64-000000000001",
    "01a0d78c-ca52-7d19-8b64-000000000002",
    "01a0d78c-ca52-7d19-8b64-000000000003",
];

/// 快照里有写还在跑的那几份字的策略。
fn telling() -> Policy {
    let mut policy = policy();
    policy.reports.others = true;
    policy
}

/// 派出去 `j1`（快）、`j2`、`j3`（慢），回报照 j1、j3、j2 的先后到，她每份回一句。探针的工具面只有 `read`、`write`，
/// 派任务借 `read` 的名字（同 `probe.rs` 的有回报的会话）。
fn three(policy: fn() -> Policy) -> Stage {
    let mut s = stage_with(policy);
    s.model([
        Line::calls(
            "我分头派出去。",
            &[
                ("read", r#"{"path":"a"}"#),
                ("read", r#"{"path":"b"}"#),
                ("read", r#"{"path":"c"}"#),
            ],
        ),
        Line::says("派出去了，等它们回来。"),
    ]);
    s.tools([
        Play::starts_agent(1, "写 a.txt", CHILDREN[0]),
        Play::starts_agent(2, "数 src 的行数", CHILDREN[1]),
        Play::starts_agent(3, "查 CI 为什么红", CHILDREN[2]),
    ]);
    s.say("派三个子代理分头做，都回来以后汇总");
    for (job, said) in [
        (1, "a.txt 写好了。"),
        (3, "CI 红在 macOS。"),
        (2, "一共 812 行。"),
    ] {
        s.advance(1);
        s.model([Line::says("收到。")]);
        s.child_reports(job, CHILDREN[job as usize - 1], ChildReason::Done, said);
    }
    s
}

/// 每份回报开的那一轮第一次请求的最后一块，照先后。
fn opened(s: &Stage) -> Vec<String> {
    s.requests()[2..]
        .iter()
        .map(|(_, request)| match request.messages.last() {
            Some(Message::User { blocks }) => match blocks.last() {
                Some(Block::Text(Text { text, .. })) => text.clone(),
                other => panic!("最后一块应该是回报：{other:?}"),
            },
            other => panic!("最后一条应该是 user：{other:?}"),
        })
        .collect()
}

#[test]
fn each_report_says_who_else_is_still_running() {
    let s = three(telling);
    if let Err(why) = check(&sent(&s)) {
        panic!("{why}");
    }
    let opened = opened(&s);
    assert_eq!(opened.len(), 3, "{opened:#?}");
    let tails = [
        "</subagent-report>\nStill running: j2 \"数 src 的行数\", j3 \"查 CI 为什么红\".\n",
        "</subagent-report>\nStill running: j2 \"数 src 的行数\".\n",
        "</subagent-report>\nNo other subagents are running.\n",
    ];
    for (block, tail) in opened.iter().zip(tails) {
        assert!(block.ends_with(tail), "{block}");
    }
}

#[test]
fn an_old_snapshot_renders_the_reports_as_before() {
    let old = opened(&three(policy));
    let new = opened(&three(telling));
    for (old, new) in old.iter().zip(&new) {
        assert!(!old.contains("running"), "{old}");
        let kept = new.rfind("</subagent-report>\n").unwrap() + "</subagent-report>\n".len();
        assert_eq!(old, &new[..kept], "只少末尾那一句");
    }
}
