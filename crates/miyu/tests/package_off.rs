//! 停用了的包带的命令（施工 PK-12，`internal/blueprint/cli/main.md`「参数写错时」）：真二进制走一遍。数据根里装着一个带子命令
//! `probe` 的包（程序就是 `miyu` 自己），开关的文件里写它关了：敲 `miyu probe` 说「软件包 probe 已停用」、提示用
//! `miyu pkg enable probe` 启用（本机存着的软件源索引里也有它的照样不说去装），退出码 2，不拉起核心；开着的照常转交，没写
//! 开关的不当成停用了。

use std::process::{Command, Output};

use crate::support::{Home, MIYU};

/// 装上包 `probe`：子命令 `probe` 跑 `miyu`。
fn install(home: &Home) {
    let dir = home.root.packages().join("probe");
    std::fs::create_dir_all(&dir).expect("建得了目录");
    let manifest = "[package]\nprotocol = [1, 1]\nname = { en = \"P\" }\n\n[command]\nname = \"probe\"\n\
                    program = \"miyu\"\nabout = { en = \"Probe it\" }\n\n[ui]\n";
    std::fs::write(dir.join("package.toml"), manifest).expect("写得进");
}

/// 开关的文件里 `probe` 开没开。
fn switched(home: &Home, on: bool) {
    let file = home.root.extensions_file();
    std::fs::create_dir_all(file.parent().expect("有上一级")).expect("建得了目录");
    let switches = serde_json::json!({"version": 1, "on": {"probe": on}});
    std::fs::write(file, switches.to_string()).expect("写得进");
}

/// 在临时的数据根上跑 `miyu <args>`，界面语言是 `lang`。
fn miyu(home: &Home, lang: &str, args: &[&str]) -> Output {
    Command::new(MIYU)
        .args(args)
        .env("MIYU_HOME", home.root.path())
        .env("MIYU_RESOURCES", crate::support::resources())
        .envs(crate::support::offline(home.root.path()))
        .env("LANG", lang)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .output()
        .expect("跑得起来")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr)
        .trim_end()
        .to_string()
}

#[test]
fn a_command_of_a_disabled_package_says_how_to_enable_it() {
    let home = Home::new();
    install(&home);
    switched(&home, false);
    // 本机存着的软件源索引里也有它（im 会话 12-03 实测的样子）：以前照索引说「去安装」，装着的优先。
    let index = home.root.official_feed().join("index.json");
    std::fs::create_dir_all(index.parent().expect("有上一级")).expect("建得了目录");
    let offered =
        serde_json::json!({"packages": [{"id": "probe", "provides": {"command": ["probe"]}}]});
    std::fs::write(index, offered.to_string()).expect("写得进");
    let said = miyu(&home, "zh_CN.UTF-8", &["probe"]);
    assert_eq!(said.status.code(), Some(2));
    assert_eq!(
        stderr(&said),
        "miyu: 软件包 probe 已停用\n提示：用 'miyu pkg enable probe' 启用"
    );
    let said = miyu(&home, "C", &["probe", "--help"]);
    assert_eq!(said.status.code(), Some(2));
    assert_eq!(
        stderr(&said),
        "miyu: package probe is disabled\nhint: enable it with 'miyu pkg enable probe'"
    );
    assert!(!home.root.run().join("socket").exists(), "没拉起核心");
    assert!(home.core_log().is_empty(), "核心没起来过");
}

#[test]
fn an_enabled_or_unswitched_package_command_is_handed_over_as_before() {
    let home = Home::new();
    install(&home);
    for on in [None, Some(true)] {
        if let Some(on) = on {
            switched(&home, on);
        }
        let help = miyu(&home, "C", &["probe", "--help"]);
        assert_eq!(help.status.code(), Some(0), "{on:?}：{}", stderr(&help));
        assert!(
            String::from_utf8_lossy(&help.stdout).starts_with("Usage: miyu"),
            "照常转交：{on:?}"
        );
    }
    let unknown = miyu(&home, "C", &["hello"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert_eq!(
        stderr(&unknown),
        "miyu: unknown command 'hello'\nhint: see 'miyu --help'",
        "别的不认识的照旧"
    );
}
