//! 软件包清单的读法（施工 9-1 上）：每一格读成什么；每一种写错报哪个代码、第几行。

use super::*;

/// 终端界面的会话 2026-10-07 给的那份草稿。
const TUI: &str = r#"[package]
version = "0.0.1"
protocol = [1, 1]
name = { en = "Terminal interface", zh = "终端界面", ja = "ターミナル画面" }
summary = { en = "Chat with the AI in the terminal", zh = "在终端里和 AI 对话" }

[command]
name = "tui"
program = "miyu-tui"
about = { en = "Open the terminal interface", zh = "打开终端界面", ja = "ターミナル画面を開く" }

[ui]
opens = ["config"]
"#;

/// 通讯平台的桥那种：核心拉起，带检查。
const BRIDGE: &str = r#"[package]
protocol = [1, 2]
name = { en = "QQ bridge" }

[command]
name = "onebot"
program = "miyu-onebot"
about = { en = "QQ bridge over OneBot" }

[process]
args = ["serve"]
start = "manual"

[check]
args = ["check"]

[settings.token]
type = "secret"
layers = ["system"]
name = { en = "NapCat token" }
"#;

/// 读错了的：代码、第几行。
fn wrong(text: &str) -> (Code, Option<usize>) {
    let problem = read(text).expect_err("应该读不成");
    (problem.code, problem.line)
}

#[test]
fn a_ui_package_reads_every_field() {
    let manifest = read(TUI).unwrap();
    assert_eq!(manifest.kind, PackageKind::Ui);
    assert_eq!(manifest.version.as_deref(), Some("0.0.1"));
    assert_eq!(manifest.protocol, Some([1, 1]));
    assert_eq!(
        manifest.name.get("zh").map(String::as_str),
        Some("终端界面")
    );
    assert_eq!(manifest.summary.len(), 2);
    let command = manifest.command().cloned().unwrap();
    assert!(command.args.is_empty(), "旧的一张 [command] 没有 args");
    assert_eq!(
        (command.name.as_str(), command.program.as_str()),
        ("tui", "miyu-tui")
    );
    assert_eq!(command.about.len(), 3);
    let ui = manifest.ui.unwrap();
    assert_eq!(ui.opens, ["config"]);
    assert_eq!(ui.pages_dir, None);
    assert_eq!((manifest.process, manifest.check), (None, None));
}

#[test]
fn a_process_package_reads_its_start_check_and_settings() {
    let manifest = read(BRIDGE).unwrap();
    assert_eq!(manifest.kind, PackageKind::Process);
    assert_eq!(manifest.protocol, Some([1, 2]));
    assert_eq!(manifest.version, None);
    assert_eq!(
        manifest.process,
        Some(Process {
            args: vec!["serve".to_string()],
            start: Start::Manual,
            idle_seconds: None,
            capabilities: Vec::new(),
        })
    );
    assert_eq!(
        manifest.check,
        Some(Check {
            args: vec!["check".to_string()],
        })
    );
    assert_eq!(manifest.settings.len(), 1);
    assert_eq!(manifest.settings[0].kind, SettingKind::Secret);
    let always = BRIDGE.replace("start = \"manual\"", "start = \"always\"");
    assert_eq!(read(&always).unwrap().process.unwrap().start, Start::Always);
    let bare = BRIDGE.replace("args = [\"serve\"]\nstart = \"manual\"\n", "");
    assert_eq!(
        read(&bare).unwrap().process,
        Some(Process {
            args: Vec::new(),
            start: Start::Manual,
            idle_seconds: None,
            capabilities: Vec::new(),
        }),
        "都不写：没有参数、等开关、不要能力"
    );
}

/// 每人一份的扩展拿掉了（施工 SU-2 下）：`[process] scope` 不认，同别的没有的键。
#[test]
fn a_process_scope_is_no_longer_a_key() {
    let each = BRIDGE.replace(
        "start = \"manual\"\n",
        "start = \"manual\"\nscope = \"account\"\n",
    );
    assert_ne!(each, BRIDGE, "锚点对得上");
    assert_eq!(read(&each).unwrap_err().code, Code::UnknownKey);
}

#[test]
fn the_smallest_manifest_has_a_kind_a_protocol_and_a_name() {
    let manifest = read("[package]\nprotocol = [1, 1]\nname = { en = \"x\" }\n\n[ui]\n").unwrap();
    assert_eq!(manifest.kind, PackageKind::Ui, "照 [ui] 认");
    assert_eq!(
        (manifest.commands, manifest.ui),
        (
            Vec::new(),
            Some(Pages {
                opens: Vec::new(),
                pages_dir: None
            })
        )
    );
}

#[test]
fn broken_toml_and_unknown_or_misplaced_tables_say_where() {
    assert_eq!(wrong("[package\n"), (Code::Syntax, Some(1)));
    assert_eq!(
        wrong(&format!("{TUI}\n[voice]\nx = 1\n")).0,
        Code::UnknownTable
    );
    assert_eq!(wrong("package = 1\n"), (Code::NotATable, Some(1)));
    assert_eq!(
        wrong(&format!("{TUI}\n[connection]\nplatform = \"qq\"\n")).0,
        Code::WrongKind,
        "界面不能写平台接入"
    );
    assert_eq!(wrong("[command]\nname = \"x\"\n"), (Code::MissingKey, None));
}

/// 只带一条子命令的包（施工 PK-1，迁移程序）：没有程序表、没写协议，是 `bundle`，子命令照读；写了协议的照旧少程序表。
#[test]
fn a_package_with_only_a_command_is_a_bundle() {
    let command_only = TUI
        .replace("\n[ui]\nopens = [\"config\"]\n", "\n")
        .replace("protocol = [1, 1]\n", "");
    let bundle = read(&command_only).expect("只带子命令的读得成");
    assert_eq!(bundle.kind, PackageKind::Bundle);
    assert_eq!(bundle.protocol, None);
    assert_eq!(
        bundle.command().map(|command| command.name.as_str()),
        Some("tui")
    );
    let speaking = TUI.replace("\n[ui]\nopens = [\"config\"]\n", "\n");
    assert_eq!(
        wrong(&speaking),
        (Code::MissingKey, None),
        "写了协议就是程序"
    );
}

#[test]
fn every_package_field_is_checked() {
    let nothing = TUI.replace("\n[ui]\n", "");
    assert_eq!(
        wrong(&nothing),
        (Code::MissingKey, None),
        "写了 [command]、没有程序表"
    );
    // 程序、服务、吉祥物都没写的（施工 X-13 上）：只带技能、脚本的包，是 bundle。
    let content = read("[package]\nname = { en = \"Notes\" }\n").expect("只写 [package] 的读得成");
    assert_eq!(content.kind, PackageKind::Bundle);
    assert_eq!(content.protocol, None);
    assert_eq!(
        wrong(&TUI.replace("[package]\n", "[package]\nkind = \"ui\"\n")),
        (Code::UnknownKey, Some(2))
    );
    assert_eq!(
        wrong(&TUI.replace("version = \"0.0.1\"", "version = 1")),
        (Code::NotText, Some(2))
    );
    for protocol in ["[2, 1]", "[1]", "[-1, 1]", "\"1\""] {
        let text = TUI.replace("[1, 1]", protocol);
        assert_eq!(wrong(&text), (Code::BadProtocol, Some(3)), "{protocol}");
    }
    assert_eq!(
        wrong(&TUI.replace("name = { en = \"Terminal", "name = { fr = \"Terminal")).0,
        Code::UnknownLanguage
    );
    assert_eq!(
        wrong(&TUI.replace("\nname = {", "\nnom = {")).0,
        Code::UnknownKey
    );
    let no_name = TUI.replace(
        "name = { en = \"Terminal interface\", zh = \"终端界面\", ja = \"ターミナル画面\" }\n",
        "",
    );
    assert_eq!(wrong(&no_name), (Code::MissingKey, Some(1)));
    assert_eq!(
        wrong(&TUI.replace("summary = {", "summary = 1 #")).0,
        Code::NotPhrases
    );
}

#[test]
fn every_command_field_is_checked() {
    for name in ["\"Tui\"", "\"1tui\"", "\"t_ui\"", "\"\"", "1"] {
        let text = TUI.replace("name = \"tui\"", &format!("name = {name}"));
        assert_eq!(wrong(&text).0, Code::BadCommandName, "{name}");
    }
    for program in ["\"bin/miyu-tui\"", "\"bin\\\\miyu-tui\"", "\"\"", "\"..\""] {
        let text = TUI.replace("\"miyu-tui\"", program);
        assert_eq!(wrong(&text).0, Code::BadProgram, "{program}");
    }
    let no_about = TUI.replace(
        "about = { en = \"Open the terminal interface\", zh = \"打开终端界面\", ja = \"ターミナル画面を開く\" }\n",
        "",
    );
    assert_eq!(wrong(&no_about), (Code::MissingKey, Some(7)));
}

#[test]
fn process_ui_and_check_fields_are_checked() {
    assert_eq!(
        wrong(&BRIDGE.replace("\"manual\"", "\"later\"")).0,
        Code::BadStart
    );
    assert_eq!(
        wrong(&BRIDGE.replace("[\"serve\"]", "\"serve\"")).0,
        Code::NotTexts
    );
    assert_eq!(
        wrong(&BRIDGE.replace("args = [\"check\"]", "args = [1]")).0,
        Code::NotTexts
    );
    let no_command =
        "[package]\nprotocol = [1, 1]\nname = { en = \"x\" }\n\n[process]\nargs = []\n";
    assert_eq!(wrong(no_command), (Code::NeedsCommand, Some(5)));
    let check_alone =
        "[package]\nprotocol = [1, 1]\nname = { en = \"x\" }\n\n[check]\nargs = []\n\n[ui]\n";
    assert_eq!(wrong(check_alone), (Code::NeedsCommand, Some(5)));
    for page in ["\"Config\"", "\"\"", "1"] {
        let text = TUI.replace("\"config\"", page);
        assert_eq!(wrong(&text).0, Code::BadPage, "{page}");
    }
    for dir in [
        "\"/srv/web\"",
        "\"../web\"",
        "\"web/../../x\"",
        "\"\"",
        "\"C:\\\\web\"",
    ] {
        let text = format!("{TUI}pages_dir = {dir}\n");
        assert_eq!(wrong(&text).0, Code::BadPagesDir, "{dir}");
    }
    let pages = format!("{TUI}pages_dir = \"web/pages\"\n");
    assert_eq!(
        read(&pages).unwrap().ui.unwrap().pages_dir.as_deref(),
        Some("web/pages")
    );
    assert_eq!(
        wrong(&format!("{TUI}theme = \"dark\"\n")).0,
        Code::UnknownKey
    );
}

/// 能力（施工 9-4 下上）：`[process] capabilities` 只认 05 第三节的十六个名字（施工 N-5 加了 `search`），照那张表的先后排好；不认识的、重复的、
/// 不是字的列表说是哪一处。
#[test]
fn capabilities_are_read_in_the_table_order() {
    let declared = BRIDGE.replace(
        "start = \"manual\"\n",
        "start = \"manual\"\ncapabilities = [\"network\", \"sessions.drive\", \"act_for_external\", \"events.read\"]\n",
    );
    let process = read(&declared).unwrap().process.unwrap();
    assert_eq!(
        process.capabilities,
        [
            Capability::EventsRead,
            Capability::SessionsDrive,
            Capability::ActForExternal,
            Capability::Network,
        ]
    );
    assert_eq!(
        Capability::ALL.map(Capability::as_str),
        [
            "tools",
            "tools.commands",
            "commands",
            "widgets",
            "context.inject",
            "context.system",
            "tool.guard",
            "tool.rewrite",
            "events.read",
            "events.write",
            "sessions.drive",
            "packages.call",
            "search",
            "model.driver",
            "provider.key",
            "act_for_external",
            "login.page",
            "network",
            "fs.read",
            "fs.write",
            "audio.record",
            "audio.play",
            "memory.write",
            "notify",
        ]
    );
    for name in Capability::ALL.map(Capability::as_str) {
        assert_eq!(Capability::parse(name).map(Capability::as_str), Some(name));
    }
    // 出厂的也要人批的只有 `provider.key`（施工 PK-1）、`login.page`（施工 LP-1）。
    let by_person: Vec<&str> = Capability::ALL
        .into_iter()
        .filter(|capability| capability.needs_person())
        .map(Capability::as_str)
        .collect();
    assert_eq!(by_person, ["provider.key", "login.page"]);
    for (list, code) in [
        ("[\"telepathy\"]", Code::BadCapability),
        ("[\"network\", \"network\"]", Code::BadCapability),
        ("\"network\"", Code::NotTexts),
        ("[1]", Code::NotTexts),
    ] {
        let text = BRIDGE.replace(
            "start = \"manual\"\n",
            &format!("start = \"manual\"\ncapabilities = {list}\n"),
        );
        assert_eq!(wrong(&text), (code, Some(13)), "{list}");
    }
    assert_eq!(Code::BadCapability.as_str(), "bad_capability");
}

#[test]
fn every_code_has_a_name_and_the_message_is_english() {
    let problem = read("[package]\n\n[ui]\n\n[process]\n").unwrap_err();
    assert_eq!(problem.code.as_str(), "two_programs");
    assert_eq!(problem.detail, "[ui], [process]");
    assert_eq!(
        problem.message,
        "a package carries one program: [ui] and [process] can't both be here"
    );
    assert_eq!(
        problem.to_string(),
        "line 5: a package carries one program: [ui] and [process] can't both be here"
    );
}

/// 包要什么（施工 X-25）：`[package] needs` 只认 `images`；没写的是空的，不认识的、重复的报 `bad_needs`、说是哪一行。
#[test]
fn needs_are_read_and_unknown_ones_are_refused() {
    assert!(read(BRIDGE).unwrap().needs.is_empty(), "没写的是空的");
    let images = BRIDGE.replace(
        "name = { en = \"QQ bridge\" }\n",
        "name = { en = \"QQ bridge\" }\nneeds = [\"images\"]\n",
    );
    assert_eq!(read(&images).unwrap().needs, [Need::Images]);
    let unknown = images.replace("[\"images\"]", "[\"sound\"]");
    assert_eq!(wrong(&unknown), (Code::BadNeeds, Some(4)));
    let twice = images.replace("[\"images\"]", "[\"images\", \"images\"]");
    assert_eq!(wrong(&twice), (Code::BadNeeds, Some(4)));
    assert_eq!(Code::BadNeeds.as_str(), "bad_needs");
}

/// 能装在哪几种系统上（施工 G-1）：`[package] targets` 照固定的先后排好；没写的是空的（哪种都能装），不认识的、重复的报
/// `bad_targets`、说是哪一行。
#[test]
fn targets_are_read_in_order_and_unknown_ones_are_refused() {
    assert!(read(BRIDGE).unwrap().targets.is_empty(), "没写的是空的");
    let two = BRIDGE.replace(
        "name = { en = \"QQ bridge\" }\n",
        "name = { en = \"QQ bridge\" }\ntargets = [\"windows-x86_64\", \"linux-x86_64\"]\n",
    );
    assert_eq!(
        read(&two).unwrap().targets,
        [Target::LinuxX86_64, Target::WindowsX86_64],
        "照固定的先后"
    );
    let unknown = two.replace("\"windows-x86_64\"", "\"macos-x86_64\"");
    assert_eq!(wrong(&unknown), (Code::BadTargets, Some(4)));
    let twice = two.replace("\"windows-x86_64\"", "\"linux-x86_64\"");
    assert_eq!(wrong(&twice), (Code::BadTargets, Some(4)));
    assert_eq!(Code::BadTargets.as_str(), "bad_targets");
    for target in Target::ALL {
        assert_eq!(Target::parse(target.as_str()), Some(target));
    }
}

/// 前缀（施工 PN-1，设计 48 第二节）：写了的照写的，没写的照包编号；写法不像包编号的报 `bad_prefix`、说是哪一行。
#[test]
fn the_prefix_defaults_to_the_package_id() {
    let bridge = read(BRIDGE).unwrap();
    assert_eq!(bridge.prefix, None);
    assert_eq!(bridge.prefix_of("im-bridge"), "im-bridge", "没写的照包编号");
    let short = BRIDGE.replace(
        "name = { en = \"QQ bridge\" }\n",
        "name = { en = \"QQ bridge\" }\nprefix = \"im\"\n",
    );
    assert_eq!(read(&short).unwrap().prefix_of("im-bridge"), "im");
    for bad in ["\"Im\"", "\"im.qq\"", "\"\"", "1"] {
        let text = short.replace("\"im\"", bad);
        let code = if bad == "1" {
            Code::NotText
        } else {
            Code::BadPrefix
        };
        assert_eq!(wrong(&text), (code, Some(4)), "{bad}");
    }
    assert_eq!(Code::BadPrefix.as_str(), "bad_prefix");
}

#[test]
fn a_newer_miyu_is_said_instead_of_unknown_keys() {
    let text = "[package]\nname = { en = \"N\" }\nmiyu = \"99.0.0\"\nfuture = true\n";
    let problem = read_for(text, "0.1.0").expect_err("要更新");
    assert_eq!(
        (problem.code, problem.detail.as_str()),
        (Code::NeedsNewerMiyu, "99.0.0")
    );
    assert_eq!(wrong(text).0, Code::UnknownKey, "不比的照旧报不认识的键");
    let fits = "[package]\nname = { en = \"N\" }\nmiyu = \"0.1.0\"\n";
    assert!(read_for(fits, "0.1.0").is_ok(), "一样的照常读");
    assert!(read(fits).is_ok(), "不比的也认这一格");
    assert_eq!(
        wrong("[package]\nname = { en = \"N\" }\nmiyu = \"1.2\"\n"),
        (Code::BadMiyu, Some(3))
    );
    assert_eq!(
        wrong("[package]\nname = { en = \"N\" }\nmiyu = 1\n").0,
        Code::BadMiyu
    );
}

/// 只带脚本的包也能写配置项（施工 PS-1）：规矩同 process 包那一张表，读成了还是 bundle；密钥类的照旧不能写默认值。
#[test]
fn a_bundle_can_declare_settings() {
    let text = "[package]\nname = { en = \"Draw\" }\n\n[settings.endpoint]\ntype = \"url\"\ndefault = \"https://example.com/v1\"\nname = { en = \"Endpoint\" }\n\n[settings.key]\ntype = \"secret\"\nname = { en = \"API key\" }\n";
    let manifest = read(text).expect("bundle 写配置项读得成");
    assert_eq!(manifest.kind, PackageKind::Bundle);
    let names: Vec<&str> = manifest
        .settings
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(names, ["endpoint", "key"]);
    let defaulted = text.replace(
        "type = \"secret\"\n",
        "type = \"secret\"\ndefault = \"sk-1\"\n",
    );
    assert!(read(&defaulted).is_err(), "密钥写了默认值不收");
}

#[test]
fn process_idle_only_accepts_positive_integer_and_tool_capabilities() {
    let with = |entries: &str| BRIDGE.replace("[process]", &format!("[process]\n{entries}"));
    assert!(read(&with("idle_seconds = 1\ncapabilities = [\"tools\"]")).is_ok());
    for entries in [
        "idle_seconds = 0\ncapabilities = [\"tools\"]",
        "idle_seconds = 1.5\ncapabilities = [\"tools\"]",
        "idle_seconds = 1",
        "idle_seconds = 1\ncapabilities = [\"tools\", \"events.read\"]",
    ] {
        assert!(read(&with(entries)).is_err(), "{entries}");
    }
}
