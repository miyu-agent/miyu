//! 发回去的思考被当成绑在别的对话上拒了（施工 AN-1，`internal/blueprint/drivers/anthropic.md`「出错分类」的「思考被拒」）：
//! 只有 `anthropic` 驱动认，HTTP 400、原话里有 `The block is bound to a different conversation.` 这一句。分类照旧 `other`。

use crate::support::{deepseek, texts};
use miyu_drivers::classify::{Classified, Failure};
use miyu_drivers::{Anthropic, Driver, OpenAiChat};
use miyu_kernel::event::ErrorClass;
use serde_json::json;

/// 官方文档给的原话（2026-12-17 查的），点名的位置是 `at`。
fn said(at: &str) -> String {
    format!(
        "{at}: Invalid `signature` in `thinking` block. The block is bound to a different conversation. Remove the block, or set `thinking.block_binding.prefix_mismatch_behavior` to \"drop_block\"."
    )
}

/// 这一家的错误体。
fn body(message: &str) -> String {
    json!({"type": "error", "error": {"type": "invalid_request_error", "message": message}})
        .to_string()
}

/// 驱动 `driver` 照状态 `status`、响应体 `body` 分的类。
fn classify(driver: &dyn Driver, status: Option<u16>, body: &str) -> Classified {
    driver.classify(&Failure {
        status,
        headers: &[],
        body: body.as_bytes(),
    })
}

#[test]
fn the_documented_rejection_is_recognised_wherever_it_points() {
    let driver = Anthropic::new(texts());
    let beta = format!(
        "{} This feature requires the `anthropic-beta` header.",
        said("messages.1.content.0")
    );
    for message in [
        said("messages.1.content.0"),
        beta,
        said("messages.7.content.3"),
    ] {
        let classified = classify(&driver, Some(400), &body(&message));
        assert!(classified.bound, "{message}");
        assert_eq!(classified.error.class, ErrorClass::Unclassified, "分类照旧");
        assert_eq!(classified.error.status, Some(400));
    }
}

#[test]
fn other_signature_errors_and_other_drivers_are_not_it() {
    let driver = Anthropic::new(texts());
    let tampered = body("messages.1.content.0: Invalid `signature` in `thinking` block.");
    assert!(
        !classify(&driver, Some(400), &tampered).bound,
        "签名被改过的不是这一种"
    );
    let plain = body("Invalid signature in thinking block.");
    assert!(!classify(&driver, Some(400), &plain).bound);
    let bound = body(&said("messages.1.content.0"));
    assert!(
        !classify(&driver, Some(500), &bound).bound,
        "不是 400 的不认"
    );
    assert!(!classify(&driver, None, &bound).bound, "流里报的不认");
    let chat = OpenAiChat::new(deepseek(), texts());
    assert!(!classify(&chat, Some(400), &bound).bound, "别的驱动不认");
}
