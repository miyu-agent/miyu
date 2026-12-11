//! 种类多的两种、必需、平台接入、依赖、小程序（施工 F-1，设计 30 第二节、第五节、第六节）：读成什么；写在不给的种类里、写错
//! 了报哪个代码、第几行。

use crate::package::{Code, Connection, Dependency, PackageKind, Worker, read};

/// 内置模型那种小程序。
const EMBED: &str = r#"[package]
protocol = [1, 1]
name = { en = "Built-in model", zh = "内置模型" }

[worker]
program = "miyu-embed"
args = ["serve"]
"#;

/// 人格记忆那种：内置、推荐内置模型。
const MEMORY: &str = r#"[package]
protocol = [1, 1]
name = { en = "Memory", zh = "人格记忆" }

[recommends]
workers = ["embed"]

[builtin]
"#;

/// 接入QQ 那种：扩展、平台接入。
const BRIDGE: &str = r#"[package]
protocol = [1, 1]
name = { en = "Connect QQ" }

[command]
name = "onebot"
program = "miyu-onebot"
about = { en = "QQ" }

[process]
args = ["serve"]

[connection]
platform = "qq"
"#;

/// 读错了的：代码、第几行。
fn wrong(text: &str) -> (Code, Option<usize>) {
    let problem = read(text).expect_err("应该读不成");
    (problem.code, problem.line)
}

#[test]
fn a_worker_reads_its_program_and_args() {
    let manifest = read(EMBED).unwrap();
    assert_eq!(manifest.kind, PackageKind::Worker);
    assert_eq!(
        manifest.worker,
        Some(Worker {
            program: "miyu-embed".to_string(),
            args: vec!["serve".to_string()],
        })
    );
    let bare = read(&EMBED.replace("args = [\"serve\"]\n", "")).unwrap();
    assert!(bare.worker.unwrap().args.is_empty(), "参数可以不写");
    assert!(manifest.groups.is_empty());
}

#[test]
fn a_worker_must_name_its_program() {
    let text = EMBED.replace(
        "[worker]\nprogram = \"miyu-embed\"\nargs = [\"serve\"]\n",
        "",
    );
    assert_eq!(wrong(&text), (Code::MissingKey, None));
    let text = EMBED.replace("program = \"miyu-embed\"\n", "");
    assert_eq!(wrong(&text), (Code::MissingKey, Some(5)));
    let text = EMBED.replace("\"miyu-embed\"", "\"bin/miyu-embed\"");
    assert_eq!(wrong(&text), (Code::BadProgram, Some(6)));
    let text = EMBED.replace(
        "args = [\"serve\"]",
        "args = [\"serve\"]\nstart = \"always\"",
    );
    assert_eq!(wrong(&text), (Code::UnknownKey, Some(8)));
}

#[test]
fn a_builtin_reads_what_it_recommends_and_depends_on() {
    let manifest = read(MEMORY).unwrap();
    assert_eq!(manifest.kind, PackageKind::Builtin);
    assert_eq!(ids(&manifest.recommends), ["embed"]);
    assert!(manifest.depends.is_empty());
    let text = MEMORY.replace("[recommends]", "[depends]");
    let manifest = read(&text).unwrap();
    assert_eq!(ids(&manifest.depends), ["embed"]);
    assert!(manifest.recommends.is_empty());
}

#[test]
fn dependencies_are_package_ids_listed_once() {
    let text = MEMORY.replace("[\"embed\"]", "[\"Embed\"]");
    assert_eq!(wrong(&text), (Code::BadDependency, Some(6)));
    let text = MEMORY.replace("[\"embed\"]", "[\"embed\", \"embed\"]");
    assert_eq!(wrong(&text), (Code::BadDependency, Some(6)));
    let text = MEMORY.replace("[\"embed\"]", "\"embed\"");
    assert_eq!(wrong(&text), (Code::NotTexts, Some(6)));
    let text = MEMORY.replace("workers = [\"embed\"]", "tools = [\"embed\"]");
    assert_eq!(wrong(&text), (Code::UnknownKey, Some(6)));
}

/// 依赖、推荐的编号，照写的先后。
fn ids(listed: &[Dependency]) -> Vec<&str> {
    listed.iter().map(|dep| dep.id.as_str()).collect()
}

/// 版本下限（施工 PK-2）：`packages` 里写 `<编号>>=<版本>`，照写的原样留着；别的写法、`workers` 里带下限的、同一个编号带不带
/// 下限写了两次的都是 `bad_dependency`，报在那一格。
#[test]
fn packages_may_carry_a_version_floor() {
    let text = format!(
        "{BRIDGE}\n[depends]\npackages = [\"core-x>=1.2.0\", \"plain\"]\n\n[recommends]\npackages = [\"extra>=0.1.0-rc.1\"]\n"
    );
    let manifest = read(&text).unwrap();
    assert_eq!(
        manifest.depends,
        [
            Dependency {
                id: "core-x".to_string(),
                at_least: Some("1.2.0".to_string())
            },
            Dependency {
                id: "plain".to_string(),
                at_least: None
            },
        ]
    );
    assert_eq!(manifest.recommends[0].to_string(), "extra>=0.1.0-rc.1");
    for bad in [
        "packages = [\"x>=1.2\"]",
        "packages = [\"x>1.2.0\"]",
        "packages = [\"x=1.2.0\"]",
        "packages = [\"x <= 1.2.0\"]",
        "packages = [\"x>=1.2.0\", \"x\"]",
        "packages = [\"x\"]\nworkers = [\"x>=1.0.0\"]",
        "workers = [\"y>=1.0.0\"]",
    ] {
        let text = format!("{BRIDGE}\n[depends]\n{bad}\n");
        let line = 17 + bad.matches('\n').count();
        assert_eq!(wrong(&text), (Code::BadDependency, Some(line)), "{bad}");
    }
}

#[test]
fn a_process_package_reads_its_connection() {
    let manifest = read(BRIDGE).unwrap();
    assert_eq!(
        manifest.connection,
        Some(Connection {
            platforms: vec!["qq".to_string()],
            sessions: None,
            owner: None,
        })
    );
    let text = BRIDGE.replace("platform = \"qq\"", "platform = \"QQ\"");
    assert_eq!(wrong(&text), (Code::BadPlatform, Some(14)));
    let text = BRIDGE.replace("platform = \"qq\"\n", "");
    assert_eq!(wrong(&text), (Code::MissingKey, Some(13)));
}

/// 接几个平台（施工 IM-3）：写列表的照写的先后；空的、重复的、有一个写法不对的、不是字的都是 `bad_platform`。
#[test]
fn a_connection_lists_several_platforms() {
    let text = BRIDGE.replace("platform = \"qq\"", "platform = [\"qq\", \"tg\"]");
    let connection = read(&text).unwrap().connection.expect("有");
    assert_eq!(connection.platforms, ["qq", "tg"]);
    assert!(connection.has("tg") && !connection.has("discord"));
    for bad in [
        "[]",
        "[\"qq\", \"qq\"]",
        "[\"qq\", \"TG\"]",
        "[\"qq\", 1]",
        "1",
    ] {
        let text = BRIDGE.replace("platform = \"qq\"", &format!("platform = {bad}"));
        assert_eq!(wrong(&text), (Code::BadPlatform, Some(14)), "{bad}");
    }
}

/// 场所会话列进会话列表的组名、清单声明的主人（施工 VL-1）：`sessions` 读成分语言的字；`owner` 只收这个包自己平台上的
/// 平台身份，别的平台的、没有 `:` 的、冒号后面空的、太长的、有控制字符的、不是字的都是 `bad_platform`，报在那一行。
#[test]
fn a_connection_names_its_session_group_and_owner() {
    let text = BRIDGE.replace(
        "platform = \"qq\"\n",
        "platform = [\"voice\", \"tg\"]\nsessions = { en = \"Voice\", zh = \"语音\" }\nowner = \"voice:owner\"\n",
    );
    let connection = read(&text).unwrap().connection.expect("有");
    let sessions = connection.sessions.expect("读了组名");
    assert_eq!(sessions.get("zh").map(String::as_str), Some("语音"));
    assert_eq!(sessions.get("en").map(String::as_str), Some("Voice"));
    assert_eq!(connection.owner.as_deref(), Some("voice:owner"));
    let plain = read(BRIDGE).unwrap().connection.expect("有");
    assert_eq!((plain.sessions, plain.owner), (None, None), "不写的没有");
    let long = format!("\"tg:{}\"", "x".repeat(126));
    for bad in [
        "\"qq:owner\"",
        "\"owner\"",
        "\"voice:\"",
        "\"voice:a\\u0007\"",
        long.as_str(),
        "1",
    ] {
        let text = BRIDGE.replace(
            "platform = \"qq\"\n",
            &format!("platform = [\"voice\", \"tg\"]\nowner = {bad}\n"),
        );
        assert_eq!(wrong(&text), (Code::BadPlatform, Some(15)), "{bad}");
    }
    let text = BRIDGE.replace(
        "platform = \"qq\"\n",
        "platform = \"qq\"\nsessions = \"QQ\"\n",
    );
    assert_eq!(wrong(&text), (Code::NotPhrases, Some(15)));
}

/// 组（施工 BS-1 上中）：只有内置包能写；组名照包的编号的写法、不重复；照写的先后。原来的 `required` 删了，写了照不认识的键。
#[test]
fn only_builtins_have_groups() {
    let text = BRIDGE.replace("[package]\n", "[package]\ngroups = [\"basesystem\"]\n");
    assert_eq!(wrong(&text), (Code::WrongKind, Some(2)));
    let text = MEMORY.replace("[package]\n", "[package]\ngroups = [\"Bad Name\"]\n");
    assert_eq!(wrong(&text), (Code::BadGroup, Some(2)));
    let text = MEMORY.replace("[package]\n", "[package]\ngroups = [\"a\", \"a\"]\n");
    assert_eq!(wrong(&text), (Code::BadGroup, Some(2)));
    let text = MEMORY.replace(
        "[package]\n",
        "[package]\ngroups = [\"basesystem\", \"extra\"]\n",
    );
    assert_eq!(read(&text).unwrap().groups, ["basesystem", "extra"]);
    let text = MEMORY.replace("[package]\n", "[package]\nrequired = true\n");
    assert_eq!(wrong(&text).0, Code::UnknownKey);
}

#[test]
fn each_kind_writes_only_its_own_tables() {
    let command =
        "\n[command]\nname = \"memory\"\nprogram = \"miyu-memory\"\nabout = { en = \"M\" }\n";
    let check = format!("{command}\n[check]\nargs = [\"check\"]\n");
    let settings = "\n[settings.port]\ntype = \"int\"\nname = { en = \"Port\" }\n";
    let connection = "\n[connection]\nplatform = \"qq\"\n";
    let worker = "\n[worker]\nprogram = \"miyu-embed\"\n";
    assert_eq!(
        wrong(&format!("{MEMORY}{worker}")).0,
        Code::TwoPrograms,
        "内置包再带一个小程序就是两个程序"
    );
    for extra in [command, &check, settings, connection] {
        assert_eq!(
            wrong(&format!("{MEMORY}{extra}")).0,
            Code::WrongKind,
            "内置包不能写：{extra}"
        );
    }
    let depends = read(&format!("{EMBED}\n[depends]\npackages = [\"x\"]\n")).unwrap();
    assert_eq!(
        ids(&depends.depends),
        ["x"],
        "小程序也能写依赖（施工 F-11）"
    );
    for extra in [command, &check, settings, connection] {
        assert_eq!(
            wrong(&format!("{EMBED}{extra}")).0,
            Code::WrongKind,
            "小程序不能写：{extra}"
        );
    }
    let ui = "[package]\nprotocol = [1, 1]\nname = { en = \"Web\" }\n\n[ui]\n";
    assert_eq!(wrong(&format!("{ui}{connection}")).0, Code::WrongKind);
    assert_eq!(
        wrong(&format!("{ui}{worker}")).0,
        Code::TwoPrograms,
        "小程序也是一个程序"
    );
    assert_eq!(
        wrong(&BRIDGE.replace("[connection]", "[worker]\nprogram = \"x\"\n\n[connection]")).0,
        Code::TwoPrograms
    );
}

/// 程序表至多一张（施工 F-8 上补）：第二张报在它那一行；`kind` 不再认。
#[test]
fn a_package_carries_one_program() {
    let problem = read(&format!("{MEMORY}\n[ui]\n")).expect_err("两个程序");
    assert_eq!(problem.code, Code::TwoPrograms);
    assert_eq!(problem.detail, "[ui], [builtin]");
    let kind = MEMORY.replace("[package]\n", "[package]\nkind = \"builtin\"\n");
    let problem = read(&kind).expect_err("kind 不再认");
    assert_eq!((problem.code, problem.line), (Code::UnknownKey, Some(2)));
}

/// 给别的软件调的方法（施工 X-18）：`[export] methods` 照写的先后读；不是方法名的、重复的 `bad_export`；只给扩展包。方法都在
/// 声明的名字底下（施工 BUS-5，细的在 `export/tests.rs`）。
#[test]
fn an_extension_exports_methods_by_name() {
    let manifest = read(&format!(
        "{BRIDGE}\n[export]\nprovides = [\"pics\"]\nmethods = [\"pics.add\", \"pics.by-meaning\"]\n"
    ))
    .unwrap();
    assert_eq!(manifest.export.methods, ["pics.add", "pics.by-meaning"]);
    assert!(read(BRIDGE).unwrap().export.is_empty(), "没写的是空的");
    for bad in [
        "[\"pics.Add\"]",
        "[\"pics.add\", \"pics.add\"]",
        "[\"pics.add\", \"\"]",
    ] {
        let (code, _) = wrong(&format!(
            "{BRIDGE}\n[export]\nprovides = [\"pics\"]\nmethods = {bad}\n"
        ));
        assert_eq!(code, Code::BadExport, "{bad}");
    }
    let (code, _) = wrong(&format!(
        "{MEMORY}\n[export]\nprovides = [\"pics\"]\nmethods = [\"pics.add\"]\n"
    ));
    assert_eq!(code, Code::WrongKind, "内置包不能写");
}
