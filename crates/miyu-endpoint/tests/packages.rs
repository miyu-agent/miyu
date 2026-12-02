//! 软件包清单（施工 9-1 上，`internal/blueprint/packages.md`）：真核心走一遍。`package.list` 列出出厂的、你装的，
//! 名字、说明照连接的语言挑；写错的、撞了的、协议版本对不上的带代码和给人看的一句；核心起来时读一次；`check` 查清单。
//!
//! 测试用的是仓库的资源目录：出厂的清单会越来越多（终端界面、桥），这里只断言出厂的网页和测试自己放的那几份，家目录里
//! 放的编号、子命令名都避开出厂会有的。

use serde_json::{Value, json};

use miyu_session::testkit::Script;

use crate::support::*;

/// 终端界面的会话 2026-10-07 给的那份草稿：编号、子命令名改成 `term`，出厂以后才有的 `tui` 撞不上它。
const TERM: &str = r#"[package]
version = "0.0.1"
protocol = [1, 1]
name = { en = "Terminal interface", zh = "终端界面", ja = "ターミナル画面" }
summary = { en = "Chat with the AI in the terminal", zh = "在终端里和 AI 对话" }

[command]
name = "term"
program = "miyu-tui"
about = { en = "Open the terminal interface", zh = "打开终端界面", ja = "ターミナル画面を開く" }

[ui]
opens = ["config"]
"#;

/// 你装的那一层里的一份清单。
fn mine(home: &Home, id: &str, text: &str) {
    home.write(&format!("opt/{id}/package.toml"), text);
}

/// 只留这几个编号的，照列出的先后。
fn only(packages: &[Value], ids: &[&str]) -> Vec<Value> {
    packages
        .iter()
        .filter(|package| ids.iter().any(|id| package["package"] == *id))
        .cloned()
        .collect()
}

async fn listed(home: &Home) -> Vec<Value> {
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    let reply = client.call("p1", "package.list", json!({})).await;
    let mut items = reply["result"]["packages"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .clone();
    // 装的时刻每次不一样（施工 PG-1）：装上的（读得成的）都带、出厂的都不带，查过再拿掉，下面照整项比。
    for item in &mut items {
        let at = item
            .as_object_mut()
            .and_then(|fields| fields.remove("installed_at"));
        // 清单读不成的只有原因，不带别的格。
        let readable = item.get("code").is_none() || item.get("kind").is_some();
        assert_eq!(
            at.is_some(),
            readable && item["layer"] == "home",
            "装上的带装的时刻、出厂的不带：{item}"
        );
    }
    items
}

#[tokio::test]
async fn shipped_and_home_packages_are_listed_in_the_connections_language() {
    let home = Home::new();
    mine(&home, "term", TERM);
    let packages = listed(&home).await;
    // 照数据根的方法拼：Windows 上 `join("var/lib/term")` 会留着 `/`，和核心交的 `\` 比字符串对不上。
    let state = home.root.package_state("term");
    assert_eq!(
        only(&packages, &["base-mermaid", "term"]),
        [
            json!({
                "package": "base-mermaid",
                "layer": "shipped",
                "from": "shipped",
                "source": "shipped",
                "author": "miyu-agent",
                "upstream": "https://github.com/miyu-agent/miyu",
                "kind": "builtin",
                "protocol": [1, 1],
                "name": "画 mermaid 图",
                "name_en": "Mermaid diagrams",
                "features": [],
                "provides": {},
                "state": home.root.package_state("base-mermaid").to_string_lossy(),
                "status": "ready",
                "enabled": true,
            }),
            json!({
                "package": "term",
                "layer": "home",
                "from": "local",
                "source": "unknown",
                "kind": "ui",
                "version": "0.0.1",
                "protocol": [1, 1],
                "name": "终端界面",
                "name_en": "Terminal interface",
                "summary": "在终端里和 AI 对话",
                // 英文说明（施工 PK-10）：同 `name_en`，头拿它一起搜。
                "summary_en": "Chat with the AI in the terminal",
                "command": {"name": "term", "program": "miyu-tui", "about": "打开终端界面"},
                "commands": [{"name": "term", "program": "miyu-tui", "about": "打开终端界面"}],
                "opens": ["config"],
                "provides": {"command": ["term"]},
                "state": state.to_string_lossy(),
                "status": "program_missing",
                "enabled": true,
            }),
        ],
        "握手说的是中文，照中文挑；没写的格不写"
    );
}

/// 英文说明（施工 PK-10，项目主人 2026-12-02 中文界面搜 voice 搜不到朗读）：同 `name_en`，连接不是英文的 `package.list`、
/// `package.info` 多 `summary_en`；连接是英文的、清单没写英文说明的不带。
#[tokio::test]
async fn the_english_summary_rides_along_like_the_english_name() {
    let home = Home::new();
    mine(&home, "term", TERM);
    mine(
        &home,
        "quiet",
        "[package]\nprotocol = [1, 1]\nname = { en = \"Quiet\", zh = \"安静\" }\nsummary = { zh = \"只有中文说明\" }\n\n[ui]\nopens = []\n",
    );
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    let info = client
        .call("i", "package.info", json!({"package": "term"}))
        .await;
    assert_eq!(
        info["result"]["summary_en"], "Chat with the AI in the terminal",
        "{info}"
    );
    let listed = client.call("l", "package.list", json!({})).await;
    let quiet = listed["result"]["packages"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["package"] == "quiet"))
        .unwrap_or_else(|| panic!("{listed}"));
    assert_eq!(quiet["summary"], "只有中文说明");
    assert!(
        quiet.get("summary_en").is_none(),
        "没写英文说明的不带：{quiet}"
    );
}

/// 种类多的两种、功能、平台接入、依赖、小程序（施工 F-1，设计 30）：照连接的语言列出来；没写功能的扩展包列出照包算的那一个，
/// 界面、小程序没有 `features`（施工 BS-1 上中起没有 `required`）；施工 UX-1 补起每个包都带 `enabled`。
#[tokio::test]
async fn features_connections_and_workers_are_listed() {
    let home = Home::new();
    mine(
        &home,
        "xbase",
        r#"[package]
protocol = [1, 1]
name = { en = "Base", zh = "基础" }

[features.xfiles]
name = { en = "Files", zh = "文件读写" }
summary = { zh = "读写文件" }
tools = ["read"]

[features.xcmd]
name = { en = "Commands" }

[recommends]
workers = ["xembed"]

[builtin]
"#,
    );
    mine(
        &home,
        "xbridge",
        r#"[package]
protocol = [1, 1]
name = { en = "Connect X", zh = "接入X" }

[command]
name = "xbridge"
program = "miyu-xbridge"
about = { en = "Connect X", zh = "接入X" }

[connection]
platform = "x"

[depends]
workers = ["xembed"]

[process]
"#,
    );
    mine(
        &home,
        "xembed",
        r#"[package]
protocol = [1, 1]
name = { en = "Model" }

[worker]
program = "miyu-xembed"
args = ["serve"]
"#,
    );
    let packages = listed(&home).await;
    let mut got = only(&packages, &["xbase", "xbridge", "xembed"]);
    for package in &mut got {
        package.as_object_mut().unwrap().remove("state");
    }
    assert_eq!(
        got,
        [
            json!({
                "package": "xbase",
                "layer": "home",
                "from": "local",
                "source": "unknown",
                "kind": "builtin",
                "protocol": [1, 1],
                "name": "基础",
                "name_en": "Base",
                "features": [
                    {"id": "xfiles", "name": "文件读写", "summary": "读写文件"},
                    {"id": "xcmd", "name": "Commands"},
                ],
                "recommends": {"packages": ["xembed"]},
                "provides": {"features": ["xcmd", "xfiles"]},
                "status": "ready",
                "enabled": true,
            }),
            json!({
                "package": "xbridge",
                "layer": "home",
                "from": "local",
                "source": "unknown",
                "kind": "process",
                "protocol": [1, 1],
                "name": "接入X",
                "name_en": "Connect X",
                "command": {"name": "xbridge", "program": "miyu-xbridge", "about": "接入X"},
                "commands": [{"name": "xbridge", "program": "miyu-xbridge", "about": "接入X"}],
                "process": {"args": [], "start": "manual"},
                "features": [{"id": "xbridge", "name": "接入X"}],
                "connection": {"platform": "x"},
                "depends": {"packages": ["xembed"]},
                "provides": {"command": ["xbridge"]},
                "status": "program_missing",
                "enabled": false,
            }),
            json!({
                "package": "xembed",
                "layer": "home",
                "from": "local",
                "source": "unknown",
                "kind": "worker",
                "protocol": [1, 1],
                "name": "Model",
                "worker": {"program": "miyu-xembed", "args": ["serve"]},
                "provides": {},
                "status": "program_missing",
                "enabled": true,
            }),
        ]
    );
}

/// 清单是内置包、核心里却没编进它的代码（施工 F-2，设计 30 第二节第 3 条）：照读坏了的清单报 `not_built_in`，别的不动。
#[test]
fn a_builtin_the_core_lacks_is_not_built_in() {
    let home = Home::new();
    mine(
        &home,
        "xghost",
        "[package]\nprotocol = [1, 1]\nname = { en = \"Ghost\" }\n\n[builtin]\n",
    );
    mine(&home, "term", TERM);
    let resources = miyu_store::resources::ResourceRoot::at(default_resources());
    let mut found = miyu_endpoint::packages::load(&resources, &home.root, Vec::new());
    miyu_endpoint::packages::compiled(
        &mut found,
        &[
            "base-shell",
            "base-memory",
            "base-mermaid",
            "base-net",
            "base-roleplay",
        ],
    );
    let codes: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|one| {
            let code = match &one.read {
                Ok(_) => None,
                Err(miyu_store::packages::Issue::Wrong(problem)) => Some(problem.code.as_str()),
                Err(miyu_store::packages::Issue::Unreadable(_)) => Some("unreadable"),
                Err(miyu_store::packages::Issue::Covered { .. }) => Some("shadowed"),
            };
            (one.id.as_str(), code)
        })
        .collect();
    assert!(
        codes.contains(&("xghost", Some("not_built_in"))),
        "{codes:?}"
    );
    assert!(codes.contains(&("term", None)), "不是内置的不管");
    assert!(codes.contains(&("base-shell", None)), "编进来了的照常");
    assert!(
        miyu_endpoint::packages::is_installed(&found, "base-memory"),
        "读成了的内置包算装了"
    );
    assert!(!miyu_endpoint::packages::is_installed(&found, "xghost"));
    assert!(
        !miyu_endpoint::packages::is_installed(&found, "term"),
        "只认内置包"
    );
}

#[tokio::test]
async fn broken_taken_and_mismatched_ones_carry_a_code_and_a_sentence() {
    let home = Home::new();
    mine(&home, "bad", "[package]\n\n[ui]\n\n[process]\n");
    mine(&home, "base-mermaid", TERM);
    // 子命令撞了先读到的那一份（施工 S-6 下：出厂的包都不带命令了，撞的是家目录里编号排在前面的那一份；施工 SD-1 起照盖的
    // 先后，装上的先于出厂的，由 miyu-store 的单元测试守着）。
    mine(&home, "term", TERM);
    mine(&home, "web2", TERM);
    mine(
        &home,
        "later",
        &TERM
            .replace("[1, 1]", "[2, 3]")
            .replace("\"term\"", "\"later\""),
    );
    mine(
        &home,
        "bridge",
        "[package]\nprotocol = [1, 1]\nname = { en = \"Bridge\" }\n\n[command]\nname = \"bridge\"\nprogram = \"miyu-bridge\"\nabout = { en = \"QQ\" }\n\n[process]\nargs = [\"serve\"]\n\n[check]\nargs = [\"check\"]\n",
    );
    let packages = listed(&home).await;
    let by_id = |id: &str| {
        packages
            .iter()
            .filter(|package| package["package"] == id)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        by_id("bad"),
        [json!({
            "package": "bad",
            "layer": "home",
            "code": "two_programs",
            "line": 5,
            "problem": "一个软件包只能包含一个程序：[ui], [process] 只能保留其中一个",
        })]
    );
    let mermaid = by_id("base-mermaid");
    assert_eq!(
        mermaid.len(),
        2,
        "装上的盖住出厂的（施工 SD-1，原来的 duplicate 去掉了）"
    );
    assert_eq!(mermaid[0]["layer"], "home", "{mermaid:?}");
    assert!(mermaid[0].get("shadowed").is_none() && mermaid[0].get("code").is_none());
    assert_eq!(mermaid[1]["layer"], "shipped");
    assert_eq!(mermaid[1]["shadowed"]["by"], "home", "{mermaid:?}");
    assert!(mermaid[1].get("code").is_none(), "被盖住的不算错");
    assert_eq!(by_id("web2")[0]["code"], "command_taken");
    let later = &by_id("later")[0];
    assert_eq!(later["code"], "protocol_mismatch", "{later}");
    assert_eq!(later["protocol"], json!([2, 3]));
    assert_eq!(later["command"]["name"], "later", "对不上的照样列全");
    let bridge = &by_id("bridge")[0];
    assert_eq!(
        bridge["process"],
        json!({"args": ["serve"], "start": "manual"})
    );
    assert_eq!(bridge["check"], json!({"args": ["check"]}));
}

#[tokio::test]
async fn manifests_are_read_once_when_the_core_starts() {
    let home = Home::new();
    let core = home.core(&Script::new([]));
    mine(&home, "term", TERM);
    let mut client = Client::connect(core);
    client.hello().await;
    let reply = client.call("p1", "package.list", json!({})).await;
    let ids: Vec<&str> = reply["result"]["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|package| package["package"].as_str())
        .collect();
    assert!(ids.contains(&"base-mermaid"), "{reply}");
    assert!(!ids.contains(&"term"), "起来以后才放的，重启才认：{reply}");
    assert_eq!(only(&listed(&home).await, &["term"]).len(), 1);
}

#[tokio::test]
async fn check_reads_the_manifests_from_disk() {
    let home = Home::new();
    let mut client = Client::connect(home.core(&Script::new([])));
    client.hello().await;
    mine(&home, "bad", "[package]\n\n[ui]\n\n[process]\n");
    mine(&home, "term", TERM);
    let reply = client.call("c1", "check", json!({})).await;
    let packages: Vec<&Value> = reply["result"]["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|problem| problem["kind"] == "package")
        .collect();
    assert_eq!(
        packages,
        [&json!({
            "kind": "package",
            "file": "opt/bad/package.toml",
            "code": "two_programs",
            "level": "error",
            "line": 5,
            "message": "一个软件包只能包含一个程序：[ui], [process] 只能保留其中一个",
        })],
        "{reply}"
    );
    let file = home.root.packages().join("term/package.toml");
    let reply = client
        .call("c2", "check", json!({"file": file.to_string_lossy()}))
        .await;
    assert_eq!(reply["result"], json!({"problems": []}), "{reply}");
    let file = home.root.packages().join("bad/package.toml");
    let reply = client
        .call("c3", "check", json!({"file": file.to_string_lossy()}))
        .await;
    assert_eq!(
        reply["result"]["problems"][0]["code"], "two_programs",
        "{reply}"
    );
    // 包目录里别的文件、以前那种放在 `packages/` 下的 `<编号>.toml` 都不是清单（施工 F-8 上）。
    for stray in ["term/notes.toml", "old.toml"] {
        home.write(&format!("opt/{stray}"), "x");
        let file = home.root.packages().join(stray);
        let reply = client
            .call("c4", "check", json!({"file": file.to_string_lossy()}))
            .await;
        assert_eq!(reason(&reply), Some("unknown_file"), "{stray}: {reply}");
    }
}

/// 只带 MCP 服务的包（施工 X-2）：种类是 `bundle`，不说协议；一个服务一个功能 `mcp-<服务名>`，名字是服务名；`mcp` 列出名字、
/// 拉起的命令、给哪种会话，不列环境变量；装之前看一眼的那一份列出服务名、没有程序那一格。
#[tokio::test]
async fn a_bundle_lists_its_mcp_servers_as_features() {
    let home = Home::new();
    mine(
        &home,
        "xgh",
        r#"[package]
name = { en = "GitHub tools", zh = "GitHub 工具" }

[[mcp]]
name = "xgithub"
command = ["npx", "-y", "server-github"]
env = { TOKEN = { secret = "github" } }
venues = ["local", "group"]
"#,
    );
    let packages = listed(&home).await;
    let mine = packages
        .iter()
        .find(|one| one["package"] == "xgh")
        .cloned()
        .expect("列得出");
    assert_eq!(mine["kind"], "bundle", "{mine}");
    assert!(mine.get("protocol").is_none(), "{mine}");
    assert_eq!(
        mine["features"],
        json!([{"id": "mcp-xgithub", "name": "xgithub"}])
    );
    assert_eq!(
        mine["mcp"],
        json!([{"name": "xgithub", "command": ["npx", "-y", "server-github"], "venues": ["local", "group"],
                "state": "off", "failures": 0, "on": true}]),
        "关着的服务也带状态（施工 X-4）、加载方式和全局开关（施工 X-27 补）"
    );
    assert!(!mine.to_string().contains("TOKEN"), "环境变量不列：{mine}");
}
