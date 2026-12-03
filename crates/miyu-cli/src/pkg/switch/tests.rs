//! 启用时要批的能力（施工 PK-12）：认得出核心拒的是没批能力、名字照 `package.info` 的、列出来照装之前那一份的样子。

use serde_json::json;

use super::{asking, needing, needs_approval};
use crate::language::Language;

#[test]
fn only_a_needs_approval_refusal_asks_for_capabilities() {
    let asked = json!({"message": "需要批准。", "data": {"reason": "needs_approval", "capabilities": ["network", "tools"]}});
    assert_eq!(
        needs_approval(&asked),
        Some(vec!["network".to_string(), "tools".to_string()])
    );
    let other = json!({"message": "软件包不存在。", "data": {"reason": "unknown_package"}});
    assert_eq!(needs_approval(&other), None);
}

#[test]
fn the_capabilities_are_named_from_the_info_and_listed_one_a_line() {
    let info = json!({"capabilities": [
        {"id": "tools", "name": "提供工具", "summary": "给 AI 添加可以调用的工具"},
        {"id": "network", "name": "联网", "summary": "访问网络、开端口"},
        {"id": "events.read", "name": "读取会话", "summary": "读取会话里的全部记录"},
    ]});
    let missing = ["network".to_string(), "secret".to_string()];
    let item = json!({"package": "kit", "capabilities": needing(&info, &missing)});
    assert_eq!(
        item["capabilities"],
        json!([
            {"id": "network", "name": "联网", "summary": "访问网络、开端口"},
            {"id": "secret", "name": "secret"},
        ]),
        "只列没批的、照核心拒的先后；`package.info` 里没有的名字就是编号"
    );
    assert_eq!(
        asking(&item, &Language::Chinese),
        ["需要：联网：访问网络、开端口", "      secret"]
    );
    assert_eq!(
        asking(&item, &Language::English),
        ["Needs: 联网: 访问网络、开端口", "       secret"]
    );
}
