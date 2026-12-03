use serde_json::json;

use super::*;

/// 官方的先找，再照名字找另加的源；索引坏了的、没有 `provides` 的跳过；哪个都不带的没有。
#[test]
fn the_first_index_offering_the_command_names_the_package() {
    let dir = std::env::temp_dir().join(format!("miyu-cli-offered-{}", std::process::id()));
    let write = |path: &str, value: serde_json::Value| {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().expect("有上一级")).expect("建得了");
        std::fs::write(file, value.to_string()).expect("写得进");
    };
    assert_eq!(
        offering_under((&dir.join(".sync"), &dir.join(".sources")), "web"),
        None,
        "什么都没存过"
    );
    write(
        ".sync/index.json",
        json!({"packages": [{"id": "tui", "provides": {"command": ["tui"]}}, {"id": "theme"}]}),
    );
    write(
        ".sources/a-local/index.json",
        json!({"packages": [{"id": "webui", "provides": {"command": ["web"]}}]}),
    );
    write(
        ".sources/b-other/index.json",
        json!({"packages": [{"id": "someone-tui", "provides": {"command": ["tui", "web"]}}]}),
    );
    std::fs::create_dir_all(dir.join(".sources/0-broken")).expect("建得了");
    std::fs::write(dir.join(".sources/0-broken/index.json"), "{").expect("写得进");
    assert_eq!(
        offering_under((&dir.join(".sync"), &dir.join(".sources")), "tui").as_deref(),
        Some("tui"),
        "官方的先找"
    );
    assert_eq!(
        offering_under((&dir.join(".sync"), &dir.join(".sources")), "web").as_deref(),
        Some("webui"),
        "另加的照名字"
    );
    assert_eq!(
        offering_under((&dir.join(".sync"), &dir.join(".sources")), "nope"),
        None
    );
    std::fs::remove_dir_all(&dir).expect("删得掉临时目录");
}

/// 装着的包带的命令（施工 PK-12）：停用了的说是它；开着的、没写开关的、清单写错的不算停用了。
#[test]
fn a_command_of_a_disabled_package_names_that_package() {
    use miyu_store::env::{Env, Platform};

    let dir = std::env::temp_dir().join(format!("miyu-cli-off-{}", std::process::id()));
    let env = Env {
        platform: Platform::current(),
        miyu_home: Some(dir.clone().into_os_string()),
        home: None,
        xdg_cache_home: None,
        local_app_data: None,
        miyu_resources: Some(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../resources")
                .into_os_string(),
        ),
        exe: None,
    };
    let root = DataRoot::locate(&env).expect("找得到数据根");
    let install = |id: &str, command: &str, extra: &str| {
        let folder = root.packages().join(id);
        std::fs::create_dir_all(&folder).expect("建得了");
        let manifest = format!(
            "[package]\nname = {{ en = \"P\" }}\n{extra}\n[command]\nname = \"{command}\"\nprogram = \"p\"\nabout = {{ en = \"P\" }}\n"
        );
        std::fs::write(folder.join("package.toml"), manifest).expect("写得进");
    };
    install("im", "im", "");
    install("webui", "web", "");
    install("broken", "broken", "[nonsense]\n");
    assert_eq!(switched_off_with(&env, "im"), None, "没有开关的文件");
    let etc = root.extensions_file();
    std::fs::create_dir_all(etc.parent().expect("有上一级")).expect("建得了");
    let switches = json!({"version": 1, "on": {"webui": true, "broken": false}});
    std::fs::write(root.extensions_file(), switches.to_string()).expect("写得进");
    assert_eq!(switched_off_with(&env, "im"), None, "没写开关的不猜");
    assert_eq!(switched_off_with(&env, "web"), None, "开着的");
    assert_eq!(switched_off_with(&env, "broken"), None, "清单写错的不算");
    let switches = json!({"version": 1, "on": {"im": false, "webui": true}});
    std::fs::write(root.extensions_file(), switches.to_string()).expect("写得进");
    assert_eq!(switched_off_with(&env, "im").as_deref(), Some("im"));
    assert_eq!(switched_off_with(&env, "nope"), None);
    std::fs::remove_dir_all(&dir).expect("删得掉临时目录");
}
