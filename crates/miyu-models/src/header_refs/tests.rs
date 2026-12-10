//! 手写的头里引用的密钥、环境变量（施工 PH-1 补）：谁在用、取不取得到。

use miyu_config::Layer;
use miyu_config::parse::parse;
use miyu_config::problem::Code;

use super::*;
use crate::test_support::{items, resolved};

/// 两家：`relay` 的两个头引用同一个密钥、一个环境变量，`other` 的头引用另一个密钥；`plain` 没写头。
const SOURCE: &str = "[providers.relay]\nheaders = [\"a: Bearer {secret:one}\", \"b: {env:TWO} {secret:one}\"]\n\n[providers.other]\nheaders = [\"c: {secret:three}\", \"d: {session_digest}\"]\n\n[providers.plain]\nlocal = true\n";

#[test]
fn secrets_in_header_templates_are_used_by_their_key() {
    assert_eq!(
        used(&resolved(SOURCE).values()),
        [
            ("three".to_string(), "providers.other.headers".to_string()),
            ("one".to_string(), "providers.relay.headers".to_string()),
        ],
        "照编号排，同一个键里的只算一次，环境变量不算"
    );
}

#[test]
fn unset_references_warn_with_the_name_and_no_value() {
    let parsed = parse(&items(), Layer::System, SOURCE).expect("写法对");
    let warned = missing(&parsed, Layer::System, &|name| name == "three", &|_| false);
    let seen: Vec<(Code, Option<&str>, Option<&str>)> = warned
        .iter()
        .map(|problem| {
            (
                problem.code,
                problem.key.as_deref(),
                problem.name.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (
                Code::UnknownSecret,
                Some("providers.relay.headers"),
                Some("one")
            ),
            (
                Code::EnvNotSet,
                Some("providers.relay.headers"),
                Some("TWO")
            ),
        ]
    );
    assert!(
        warned.iter().all(|problem| problem.got.is_none()),
        "不记原文"
    );
    assert!(
        missing(&parsed, Layer::System, &|_| true, &|_| true).is_empty(),
        "都取得到的不报"
    );
}
