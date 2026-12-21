//! 思考标着摘要的（施工 THS-1）：标记只在日志里给头看，组装出来的消息里没有，和没标的那一段历史一字不差。扩展的驱动收到的
//! 就是这几个字节，请求的哈希、前缀指纹也照它算。

use super::*;
use miyu_kernel::block::Block;
use miyu_kernel::request::Message;

/// 问一句、想一段再答：思考那一块是 `thought`。
fn answered(thought: &str) -> Vec<Message> {
    let mut log = Log::new();
    let hi = log.say("看看 src 目录");
    log.start(hi);
    log.reply(&format!(r#"[{thought},{{"type":"text","text":"好。"}}]"#));
    render(log.history(), &texts())
}

#[test]
fn a_marked_summary_renders_the_same_bytes_as_an_unmarked_thought() {
    let plain = answered(r#"{"type":"reasoning","text":"**看目录**"}"#);
    let marked = answered(r#"{"type":"reasoning","text":"**看目录**","summary":true}"#);
    let bytes = |messages: &[Message]| serde_json::to_string(messages).expect("写得成 JSON");
    assert_eq!(bytes(&marked), bytes(&plain));
    let Message::Assistant { blocks } = &marked[1] else {
        panic!("第二条是回复：{marked:?}");
    };
    let Block::Reasoning(thought) = &blocks[0] else {
        panic!("第一块是思考：{blocks:?}");
    };
    assert_eq!(thought.text, "**看目录**", "字还在");
}
