//! 手写的几段日志（施工 9-8 上）：替身跑不出来、内核也很少走到的几种，照日志的写法直接喂。

use std::sync::Arc;

use miyu_kernel::accumulate::Kind;
use miyu_kernel::event::{
    CompactTrigger, CompactionProgress, Event, ModelDelta, Piece, Transient, TransientBody,
};
use miyu_kernel::id::Seq;
use miyu_kernel::origin::By;
use miyu_kernel::time::Timestamp;
use miyu_view::{Body, Doing, Entry, Projector};

use crate::support::*;

/// 一行一条事件，照先后喂：翻页的样子。
fn feed(lines: &[&str]) -> Vec<Entry> {
    let mut projector = Projector::new(Arc::new(texts("en")), None);
    for line in lines {
        let event = Event::from_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        projector.event(&event);
    }
    projector.entries().to_vec()
}

const CREATED: &str = r#"{"seq":1,"at":"2026-09-25T07:00:00.000Z","kind":"session.created","by":{"kind":"person"},"cause":"cmd-0","body":{"venue":"local","policy":"sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855","permission":{"level":"full","read_only":false}}}"#;
const ASKED: &str = r#"{"seq":2,"at":"2026-09-25T07:00:01.000Z","kind":"message.user","by":{"kind":"person"},"cause":"cmd-1","body":{"blocks":[{"type":"text","text":"go"}]}}"#;
const STARTED: &str = r#"{"seq":3,"at":"2026-09-25T07:00:01.000Z","kind":"turn.started","turn":3,"by":{"kind":"kernel"},"cause":"cmd-1","body":{"trigger":2}}"#;

#[test]
fn a_message_is_heard_by_the_request_that_saw_up_to_it() {
    let entries = feed(&[
        CREATED,
        ASKED,
        STARTED,
        r#"{"seq":4,"at":"2026-09-25T07:00:02.000Z","kind":"message.user","by":{"kind":"person"},"cause":"cmd-2","body":{"blocks":[{"type":"text","text":"also"}]}}"#,
        r#"{"seq":5,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{"kind":"model","endpoint":"e","model":"m"},"cause":"cmd-1","body":{"blocks":[{"type":"text","text":"ok"}],"seen":4}}"#,
    ]);
    let also = json(&entries[1]);
    assert_eq!(also["text"], "also");
    assert!(
        also.get("queued").is_none(),
        "看到了第 4 条为止的请求听到了第 4 条：{also}"
    );
}

/// 斜杠命令模板展开成的一句（施工 X-14 上）：给人看人敲的那一行，展开的那段只给模型。
#[test]
fn a_typed_command_shows_the_line_that_was_typed() {
    let entries = feed(&[
        CREATED,
        r#"{"seq":2,"at":"2026-09-25T07:00:01.000Z","kind":"message.user","by":{"kind":"person"},"cause":"cmd-1","body":{"blocks":[{"type":"text","text":"Review a.rs carefully."}],"command":{"name":"review","text":"/review a.rs"}}}"#,
        STARTED,
    ]);
    let user = json(&entries[0]);
    assert_eq!(user["text"], "/review a.rs", "{user}");
}

#[test]
fn a_step_without_a_result_at_the_end_of_the_turn_is_cancelled() {
    let entries = feed(&[
        CREATED,
        ASKED,
        STARTED,
        r#"{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{"kind":"model","endpoint":"e","model":"m"},"cause":"cmd-1","body":{"blocks":[{"type":"tool_call","call_id":"call_4_1","name":"read","args":"{}"}],"seen":3}}"#,
        r#"{"seq":5,"at":"2026-09-25T07:00:05.000Z","kind":"turn.ended","turn":3,"by":{"kind":"kernel"},"body":{"reason":"aborted"}}"#,
    ]);
    let tool = json(of_kind(&entries, "tool")[0]);
    assert_eq!(tool["state"], "cancelled", "{tool}");
}

#[test]
fn a_delivered_message_does_not_repeat_its_recipient_but_a_failed_one_says_why() {
    let message = |status: &str| {
        let result = format!(
            r#"{{"seq":5,"at":"2026-09-25T07:00:04.000Z","kind":"tool.result","turn":3,"by":{{"kind":"tool","call_id":"call_4_1"}},"cause":"cmd-1","body":{{"call_id":"call_4_1","status":"{status}","blocks":[{{"type":"text","text":"x"}}],"human":{{"key":"core/tool-results/denied"}}}}}}"#
        );
        let entries = feed(&[
            CREATED,
            ASKED,
            STARTED,
            r#"{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{"kind":"model","endpoint":"e","model":"m"},"cause":"cmd-1","body":{"blocks":[{"type":"tool_call","call_id":"call_4_1","name":"send_message","args":"{\"to\":\"parent\",\"text\":\"hi\"}"}],"seen":3}}"#,
            &result,
        ]);
        json(of_kind(&entries, "tool")[0])["title"].clone()
    };
    let sent = message("ok");
    assert_eq!(sent["object"], "parent session");
    assert!(sent.get("said").is_none(), "送到了不写：{sent}");
    let failed = message("error");
    assert!(failed["said"].is_string(), "没送到的写为什么：{failed}");
}

/// 施工 HK-1补：命令被拒的写为什么，出错的照旧不写（有预览）。
#[test]
fn a_denied_command_says_why_but_a_failed_one_does_not() {
    let command = |status: &str, by: &str, said: &str| {
        let result = format!(
            r#"{{"seq":5,"at":"2026-09-25T07:00:04.000Z","kind":"tool.result","turn":3,"by":{by},"cause":"cmd-1","body":{{"call_id":"call_4_1","status":"{status}","blocks":[{{"type":"text","text":"x"}}],"human":{said}}}}}"#
        );
        let entries = feed(&[
            CREATED,
            ASKED,
            STARTED,
            r#"{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{"kind":"model","endpoint":"e","model":"m"},"cause":"cmd-1","body":{"blocks":[{"type":"tool_call","call_id":"call_4_1","name":"shell","args":"{\"command\":\"make\",\"description\":\"Build\"}"}],"seen":3}}"#,
            &result,
        ]);
        json(of_kind(&entries, "tool")[0])["title"].clone()
    };
    let denied = command(
        "denied",
        r#"{"kind":"module","id":"acme-guard"}"#,
        r#"{"key":"core/guard/denied","fields":{"package":"acme-guard"}}"#,
    );
    assert_eq!(denied["said"], "Blocked by acme-guard", "{denied}");
    let failed = command(
        "error",
        r#"{"kind":"tool","call_id":"call_4_1"}"#,
        r#"{"key":"core/tool-results/crashed"}"#,
    );
    assert!(failed.get("said").is_none(), "出错的命令照旧不写：{failed}");
}

/// 请求 3 的第 `index` 块的一段增量。
fn delta(index: usize, piece: Piece) -> Transient {
    Transient {
        at: Timestamp::parse("2026-09-25T07:00:02.000Z").expect("时刻合写法"),
        turn: None,
        by: By::Kernel,
        cause: None,
        body: TransientBody::ModelDelta(ModelDelta {
            seen: Seq::new(3).expect("序号从 1 数起"),
            index,
            piece,
        }),
    }
}

#[test]
fn the_next_block_starting_finishes_the_ones_before() {
    // OpenAI 兼容接口的驱动要等整个回复收完才一起报每一块的 `end`：思考不能一直「思考中」。
    let mut projector = Projector::new(Arc::new(texts("en")), None);
    for line in [CREATED, ASKED, STARTED] {
        projector.event(&Event::from_line(line).expect("合写法"));
    }
    projector.transient(&delta(0, Piece::Start(Kind::Reasoning)));
    projector.transient(&delta(0, Piece::Text("hmm".to_string())));
    let open = |p: &Projector| {
        p.entries().iter().find_map(|e| match &e.body {
            Body::Thought(t) => Some(t.open),
            _ => None,
        })
    };
    assert_eq!(open(&projector), Some(true));
    projector.transient(&delta(
        1,
        Piece::Start(Kind::ToolCall {
            name: "read".to_string(),
        }),
    ));
    assert_eq!(
        open(&projector),
        Some(false),
        "调工具那一块开始，思考就收全了"
    );
}

/// 改了文件的一步带改了哪些（施工 9-8 三补，网页的预览工作区照它认产物）：真实位置、新建（改之前没有）、改了还是移进
/// 回收站，照效果的先后。
#[test]
fn a_step_that_changed_files_lists_them() {
    const EMPTY: &str = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let result = format!(
        r#"{{"seq":5,"at":"2026-09-25T07:00:04.000Z","kind":"tool.result","turn":3,"by":{{"kind":"tool","call_id":"call_4_1"}},"cause":"cmd-1","body":{{"call_id":"call_4_1","status":"ok","blocks":[{{"type":"text","text":"done"}}],"effects":[{{"kind":"file.read","path":"/w/read.md","hash":"{EMPTY}"}},{{"kind":"file.changed","path":"/w/out/a.md","after":"{EMPTY}"}},{{"kind":"file.changed","path":"/w/b.md","before":"{EMPTY}","after":"{EMPTY}"}},{{"kind":"file.trashed","path":"/w/old.md","trash":"/t/1"}}]}}}}"#
    );
    let entries = feed(&[
        CREATED,
        ASKED,
        STARTED,
        r#"{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{"kind":"model","endpoint":"e","model":"m"},"cause":"cmd-1","body":{"blocks":[{"type":"tool_call","call_id":"call_4_1","name":"write","args":"{\"file_path\":\"out/a.md\",\"content\":\"\"}"}],"seen":3}}"#,
        &result,
    ]);
    let tool = json(of_kind(&entries, "tool")[0]);
    assert_eq!(
        tool["files"],
        serde_json::json!([
            {"path": "/w/out/a.md", "action": "created"},
            {"path": "/w/b.md", "action": "changed"},
            {"path": "/w/old.md", "action": "trashed"}
        ]),
        "读的不算：{tool}"
    );
}

/// 读的是技能的 `SKILL.md` 的一步带技能（施工 9-8 四补，网页写「使用技能 · 写技能」）：名字照效果，给人看的名字照读的那一刻
/// 记下的、照连接的语言挑（施工 9-8 五补：这种语言没写的照英文、中文的先后），没记的照交进来的字，再没有的照名字；别的读没有
/// 这一格。
#[test]
fn a_step_that_read_a_skill_names_it() {
    const EMPTY: &str = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let call = |n: u64| {
        format!(r#"{{"type":"tool_call","call_id":"call_4_{n}","name":"read","args":"{{}}"}}"#)
    };
    let asked = format!(
        r#"{{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{{"kind":"model","endpoint":"e","model":"m"}},"cause":"cmd-1","body":{{"blocks":[{},{},{},{},{}],"seen":3}}}}"#,
        call(1),
        call(2),
        call(3),
        call(4),
        call(5)
    );
    let result = |n: u64, skill: &str| {
        let effect = match skill {
            "" => format!(r#"{{"kind":"file.read","path":"/w/plain.md","hash":"{EMPTY}"}}"#),
            // 记下了显示名的：卸了包、交进来的字里没有它，也照记下的。
            "gone" => format!(
                r#"{{"kind":"file.read","path":"/s/gone/SKILL.md","hash":"{EMPTY}","skill":"gone","display_name":{{"en":"Weather report","zh":"天气报告"}}}}"#
            ),
            "notes-zh" => format!(
                r#"{{"kind":"file.read","path":"/s/notes/SKILL.md","hash":"{EMPTY}","skill":"notes","display_name":{{"zh":"记笔记"}}}}"#
            ),
            name => format!(
                r#"{{"kind":"file.read","path":"/s/{name}/SKILL.md","hash":"{EMPTY}","skill":"{name}"}}"#
            ),
        };
        format!(
            r#"{{"seq":{},"at":"2026-09-25T07:00:04.000Z","kind":"tool.result","turn":3,"by":{{"kind":"tool","call_id":"call_4_{n}"}},"cause":"cmd-1","body":{{"call_id":"call_4_{n}","status":"ok","blocks":[{{"type":"text","text":"x"}}],"effects":[{effect}]}}}}"#,
            4 + n
        )
    };
    let (a, b, c) = (result(1, "notes"), result(2, "other"), result(3, ""));
    let (d, e) = (result(4, "gone"), result(5, "notes-zh"));
    let entries = feed(&[CREATED, ASKED, STARTED, &asked, &a, &b, &c, &d, &e]);
    let skills: Vec<serde_json::Value> = of_kind(&entries, "tool")
        .into_iter()
        .map(|entry| json(entry)["skill"].clone())
        .collect();
    assert_eq!(
        skills,
        [
            serde_json::json!({"name": "notes", "title": "Notes"}),
            serde_json::json!({"name": "other", "title": "other"}),
            serde_json::Value::Null,
            serde_json::json!({"name": "gone", "title": "Weather report"}),
            serde_json::json!({"name": "notes", "title": "记笔记"}),
        ]
    );
}

/// 工具的名字（施工 9-8 六补）：结果里记下了给人看的名字的，照记下的挑连接的语言（这种语言没写的照英文、中文的先后）；没记的
/// 照核心的字、这一刻工具目录里的（交进来的字的 `tools`）；都没有的照工具名。还在跑的没有结果，照这一刻工具目录里的。
#[test]
fn a_tool_step_shows_the_name_people_see() {
    let call = |n: u64, name: &str| {
        format!(r#"{{"type":"tool_call","call_id":"call_4_{n}","name":"{name}","args":"{{}}"}}"#)
    };
    let asked = format!(
        r#"{{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{{"kind":"model","endpoint":"e","model":"m"}},"cause":"cmd-1","body":{{"blocks":[{},{},{},{}],"seen":3}}}}"#,
        call(1, "echo"),
        call(2, "weather"),
        call(3, "mcp__probe__echo"),
        call(4, "plain"),
    );
    let result = |n: u64, named: &str| {
        let named = match named {
            "" => String::new(),
            named => format!(r#","display_name":{named}"#),
        };
        format!(
            r#"{{"seq":{},"at":"2026-09-25T07:00:04.000Z","kind":"tool.result","turn":3,"by":{{"kind":"tool","call_id":"call_4_{n}"}},"cause":"cmd-1","body":{{"call_id":"call_4_{n}","status":"ok","blocks":[{{"type":"text","text":"x"}}]{named}}}}}"#,
            4 + n
        )
    };
    let names = |language: &str, lines: &[&str]| -> Vec<String> {
        let mut projector = Projector::new(Arc::new(texts(language)), None);
        for line in lines {
            projector.event(&Event::from_line(line).unwrap_or_else(|e| panic!("{line}: {e}")));
        }
        of_kind(projector.entries(), "tool")
            .into_iter()
            .map(|entry| {
                json(entry)["title"]["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_string()
            })
            .collect()
    };
    // 还在跑：没有结果，照这一刻工具目录里的，没有的照工具名。
    assert_eq!(
        names("en", &[CREATED, ASKED, STARTED, &asked]),
        ["echo", "天气", "mcp__probe__echo", "plain"]
    );
    let (a, b) = (result(1, r#"{"en":"Echo","zh":"回声"}"#), result(2, ""));
    let (c, d) = (result(3, r#"{"en":"Probe echo"}"#), result(4, ""));
    let done = [CREATED, ASKED, STARTED, &asked, &a, &b, &c, &d];
    assert_eq!(names("en", &done), ["Echo", "天气", "Probe echo", "plain"]);
    // 中文的连接挑中文；只写了英文的照英文。
    assert_eq!(names("zh", &done)[0], "回声");
    assert_eq!(names("zh", &done)[2], "Probe echo");
}

/// 扩展的工具的对象（施工 9-8 十一补，网页报的）：核心的字里没有这件工具，照这一刻工具目录里它自己说的 `subject`，标题后面
/// 跟那个参数的值。
#[test]
fn an_extension_tool_title_carries_its_own_subject() {
    let asked = r#"{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{"kind":"model","endpoint":"e","model":"m"},"cause":"cmd-1","body":{"blocks":[{"type":"tool_call","call_id":"call_4_1","name":"weather","args":"{\"city\":\"上海\"}"},{"type":"tool_call","call_id":"call_4_2","name":"plain","args":"{\"city\":\"北京\"}"}],"seen":3}}"#;
    let mut projector = Projector::new(Arc::new(texts("zh")), None);
    for line in [CREATED, ASKED, STARTED, asked] {
        projector.event(&Event::from_line(line).unwrap_or_else(|e| panic!("{line}: {e}")));
    }
    let titles: Vec<(String, serde_json::Value)> = of_kind(projector.entries(), "tool")
        .into_iter()
        .map(|entry| {
            let title = &json(entry)["title"];
            (
                title["name"].as_str().unwrap_or("").to_string(),
                title["object"].clone(),
            )
        })
        .collect();
    assert_eq!(
        titles,
        [
            ("天气".to_string(), serde_json::json!("上海")),
            ("plain".to_string(), serde_json::Value::Null),
        ],
        "没说 subject 的不跟对象"
    );
}

/// 照先后写了几个参数的（施工 PK-H1，im 报的：`qq_send` 写 `["text","request","files"]`，只带了 `request` 的那次标题后面是空的）：
/// 取第一个有值的；空字符串跳过，数组取头一项；一个都没值的不跟对象。
#[test]
fn a_tool_with_several_subjects_shows_the_first_one_with_a_value() {
    let call = |id: &str, args: &str| {
        format!(
            r#"{{"type":"tool_call","call_id":"{id}","name":"send","args":{}}}"#,
            serde_json::to_string(args).expect("写得出")
        )
    };
    let blocks = [
        call("call_4_1", r#"{"user":1,"request":"send the photo"}"#),
        call(
            "call_4_2",
            r#"{"text":"","files":["/home/alice/a.png","b.png"]}"#,
        ),
        call("call_4_3", r#"{"text":"hi","request":"later"}"#),
        call("call_4_4", r#"{"user":1,"files":[]}"#),
    ]
    .join(",");
    let asked = format!(
        r#"{{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{{"kind":"model","endpoint":"e","model":"m"}},"cause":"cmd-1","body":{{"blocks":[{blocks}],"seen":3}}}}"#
    );
    let mut projector = Projector::new(Arc::new(texts("zh")), None);
    for line in [CREATED, ASKED, STARTED, &asked] {
        projector.event(&Event::from_line(line).unwrap_or_else(|e| panic!("{line}: {e}")));
    }
    let objects: Vec<serde_json::Value> = of_kind(projector.entries(), "tool")
        .into_iter()
        .map(|entry| json(entry)["title"]["object"].clone())
        .collect();
    assert_eq!(
        objects,
        [
            serde_json::json!("send the photo"),
            serde_json::json!("~/a.png"),
            serde_json::json!("hi"),
            serde_json::Value::Null,
        ]
    );
}

/// 给人看的文件（施工 D-5）：工具卡带 `shown`，格同结果的 `file.shown`（施工 SW-1 起带 `modified`、没有 `blob`）；别的工具
/// 没有这一格。以前记的带 `blob`、没有 `modified` 的照样读得进，写出来没有 `blob`。
#[test]
fn a_step_that_showed_a_file_carries_it() {
    const BLOB: &str = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let older = format!(
        r#"{{"seq":7,"at":"2026-09-25T07:00:05.000Z","kind":"tool.result","turn":3,"by":{{"kind":"tool","call_id":"call_4_3"}},"cause":"cmd-1","body":{{"call_id":"call_4_3","status":"ok","blocks":[{{"type":"text","text":"Shown to the user.\n"}}],"effects":[{{"kind":"file.shown","path":"/w/old.png","blob":"{BLOB}","name":"old.png","media_type":"image/png","size":7}}]}}}}"#
    );
    let asked = r#"{"seq":4,"at":"2026-09-25T07:00:03.000Z","kind":"message.assistant","turn":3,"by":{"kind":"model","endpoint":"e","model":"m"},"cause":"cmd-1","body":{"blocks":[{"type":"tool_call","call_id":"call_4_1","name":"show","args":"{\"path\":\"pic.png\"}"},{"type":"tool_call","call_id":"call_4_2","name":"read","args":"{}"},{"type":"tool_call","call_id":"call_4_3","name":"show","args":"{\"path\":\"old.png\"}"}],"seen":3}}"#;
    let shown = r#"{"seq":5,"at":"2026-09-25T07:00:04.000Z","kind":"tool.result","turn":3,"by":{"kind":"tool","call_id":"call_4_1"},"cause":"cmd-1","body":{"call_id":"call_4_1","status":"ok","blocks":[{"type":"text","text":"Shown to the user.\n"}],"effects":[{"kind":"file.shown","path":"/w/pic.png","name":"pic.png","media_type":"image/png","size":7,"modified":"2026-09-25T06:59:00.123Z","title":"A chart","width":3,"height":4}]}}"#;
    let read = r#"{"seq":6,"at":"2026-09-25T07:00:04.000Z","kind":"tool.result","turn":3,"by":{"kind":"tool","call_id":"call_4_2"},"cause":"cmd-1","body":{"call_id":"call_4_2","status":"ok","blocks":[{"type":"text","text":"x"}]}}"#;
    let entries = feed(&[CREATED, ASKED, STARTED, asked, shown, read, &older]);
    let cards: Vec<serde_json::Value> = of_kind(&entries, "tool")
        .into_iter()
        .map(|entry| json(entry)["shown"].clone())
        .collect();
    assert_eq!(
        cards,
        [
            serde_json::json!({"path": "/w/pic.png", "name": "pic.png", "media_type": "image/png", "size": 7, "modified": "2026-09-25T06:59:00.123Z", "title": "A chart", "width": 3, "height": 4}),
            serde_json::Value::Null,
            serde_json::json!({"path": "/w/old.png", "name": "old.png", "media_type": "image/png", "size": 7}),
        ]
    );
}

/// 请求 3 是摘要请求时推的压缩进度（施工 VP-1）。
fn compacting(written: u64) -> Transient {
    Transient {
        body: TransientBody::CompactionProgress(CompactionProgress {
            seen: Seq::new(3).expect("序号从 1 数起"),
            trigger: CompactTrigger::Manual,
            written,
            expected: 2000,
        }),
        ..delta(0, Piece::Text(String::new()))
    }
}

/// 手动压缩写摘要的那几秒（施工 VP-1，网页 11-02 报的「压缩时一直写思考中」）：摘要请求自己的增量开了思考、正文块，`doing`
/// 照旧是在压，进度照推来的字数走；压完才清。
#[test]
fn the_summary_requests_own_blocks_keep_it_compacting() {
    let mut projector = Projector::new(Arc::new(texts("en")), None);
    for line in [CREATED, ASKED, STARTED] {
        projector.event(&Event::from_line(line).expect("合写法"));
    }
    let written = |p: &Projector| match &p.status().doing {
        Some(Doing::Compacting { written, .. }) => *written,
        other => panic!("压着的时候照旧是在压：{other:?}"),
    };
    projector.transient(&compacting(0));
    // 在想的那一段不推进度：头看到的一直是这时的状态。
    projector.transient(&delta(0, Piece::Start(Kind::Reasoning)));
    assert_eq!(written(&projector), 0);
    projector.transient(&delta(1, Piece::Start(Kind::Text)));
    assert_eq!(written(&projector), 0);
    projector.transient(&compacting(120));
    assert_eq!(written(&projector), 120, "进度照推来的字数走");
}
