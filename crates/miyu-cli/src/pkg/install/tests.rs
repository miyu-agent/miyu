use serde_json::json;

use super::already;
use crate::language::Language;

#[test]
fn already_installed_says_who_installed_it() {
    // 施工 PK-13：照 `data.layer` 说是谁装的；别的拒绝不归它说。
    let refusal = |layer: &str| json!({"message": "软件包已安装。", "data": {"reason": "already_installed", "layer": layer}});
    let chinese = |layer: &str| already(&refusal(layer), "webui", &Language::Chinese);
    assert_eq!(
        chinese("distro").as_deref(),
        Some("'webui' 已由系统的包管理器安装")
    );
    assert_eq!(
        chinese("shipped").as_deref(),
        Some("'webui' 已随 Miyu 安装")
    );
    assert_eq!(chinese("home").as_deref(), Some("'webui' 已安装"));
    assert_eq!(
        already(&refusal("distro"), "webui", &Language::English).as_deref(),
        Some("'webui' is already installed by the system package manager")
    );
    let other = json!({"message": "软件包不存在。", "data": {"reason": "unknown_package"}});
    assert_eq!(already(&other, "webui", &Language::Chinese), None);
}
