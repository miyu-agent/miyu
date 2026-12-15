//! `skill.list`（施工 X-26，`internal/blueprint/skills.md`「技能」）：三种来处各列一个（你自己放的、出厂的包带的、装的包带的），
//! 同名的只列核心实际用的那一份；给人看的名字、说明照连接的语言挑，没写的不带；路径在家目录下的写成 `~/…`。

use serde_json::{Value, json};

use miyu_session::testkit::Script;

use crate::support::{Client, Home};

/// 一份 `SKILL.md`：名字、给模型的说明，`metadata` 里另几行（每行两个空格开头）。
fn skill(name: &str, metadata: &[&str]) -> String {
    let metadata = match metadata.is_empty() {
        true => String::new(),
        false => format!("metadata:\n{}\n", metadata.join("\n")),
    };
    format!("---\nname: {name}\ndescription: Do {name}.\n{metadata}---\n\nBody.\n")
}

/// 写好三种来处的技能：家目录里的 `notes`、盖住出厂同名的 `package-creator`，你装的包 `kit` 带的 `kit-notes`。
fn written(home: &Home) {
    home.write("root/skills/notes/SKILL.md", &skill("notes", &[]));
    home.write(
        "root/skills/package-creator/SKILL.md",
        &skill("package-creator", &["  display_name: My packages"]),
    );
    home.write(
        "opt/kit/package.toml",
        "[package]\nname = { en = \"kit\" }\n",
    );
    home.write(
        "opt/kit/skills/kit-notes/SKILL.md",
        &skill(
            "kit-notes",
            &[
                "  display_name: Kit notes",
                "  display_name_ja: キットメモ",
                "  summary_zh: 只有中文的说明",
            ],
        ),
    );
}

/// 照配置的语言 `language` 起一份核心（系统的家目录当是数据根），列一次。
async fn listed(home: &Home, language: &str) -> Vec<Value> {
    home.write(
        "etc/config.toml",
        &format!("[ui]\nlanguage = \"{language}\"\n"),
    );
    let core = home.core_configured(&Script::new([]), Some(home.root.path().to_path_buf()), &[]);
    let mut client = Client::connect(core);
    client.hello().await;
    let reply = client.call("s", "skill.list", json!({})).await;
    reply["result"]["skills"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .clone()
}

/// 名字是 `name` 的那一项。
fn named<'a>(skills: &'a [Value], name: &str) -> &'a Value {
    skills
        .iter()
        .find(|one| one["name"] == name)
        .unwrap_or_else(|| panic!("没有 {name}：{skills:?}"))
}

#[tokio::test]
async fn skills_are_listed_once_each_with_where_they_come_from() {
    let home = Home::new();
    written(&home);
    let skills = listed(&home, "ja").await;
    let names: Vec<&str> = skills
        .iter()
        .map(|one| one["name"].as_str().unwrap_or_default())
        .collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted, "照名字排");
    assert_eq!(
        names
            .iter()
            .filter(|name| **name == "package-creator")
            .count(),
        1,
        "同名的只列一次：{names:?}"
    );

    assert_eq!(
        named(&skills, "notes"),
        &json!({"name": "notes", "from": "home", "path": "~/root/skills/notes/SKILL.md", "on": true}),
        "自己放的：没有包，没写给人看的两格的不带"
    );
    let mine = named(&skills, "package-creator");
    assert_eq!(
        (mine["from"].clone(), mine.get("package")),
        (json!("home"), None),
        "自己放的盖住出厂同名的：{mine}"
    );
    assert_eq!(mine["display_name"], "My packages", "{mine}");

    let shipped = named(&skills, "skill-creator");
    assert_eq!(shipped["from"], "shipped", "{shipped}");
    assert_eq!(shipped["package"], "base-authoring", "{shipped}");
    assert_eq!(
        shipped["display_name"], "スキルを書く",
        "出厂的照日文（没写日文的照英文，上面自己放的 `package-creator` 守着）：{shipped}"
    );
    assert!(
        shipped["path"].as_str().is_some_and(|path| path
            .replace('\\', "/")
            .ends_with("base-authoring/skills/skill-creator/SKILL.md")),
        "{shipped}"
    );

    let kit = named(&skills, "kit-notes");
    assert_eq!(
        kit,
        &json!({
            "name": "kit-notes",
            "from": "package",
            "package": "kit",
            "display_name": "キットメモ",
            "summary": "只有中文的说明",
            "path": "~/opt/kit/skills/kit-notes/SKILL.md",
            "on": true,
        }),
        "装的包带的：照日文挑，没写日文、英文的说明照中文"
    );
}

#[tokio::test]
async fn names_follow_the_connection_language() {
    let home = Home::new();
    written(&home);
    let english = listed(&home, "en").await;
    let kit = named(&english, "kit-notes");
    assert_eq!(kit["display_name"], "Kit notes", "{kit}");
    assert_eq!(kit["summary"], "只有中文的说明", "{kit}");
    let chinese = listed(&home, "zh").await;
    assert_eq!(
        named(&chinese, "skill-creator")["display_name"],
        "写技能",
        "出厂的照中文"
    );
    assert_eq!(named(&chinese, "kit-notes")["display_name"], "Kit notes");
}

/// 照收了、但不合格式的技能（施工 PT-2 上）：`skill.list` 那一项带 `warnings`，码同 `miyu check`，话照连接的语言；没警告的不带。
/// `miyu check` 报同样的码。
#[tokio::test]
async fn slips_in_a_skill_come_with_warnings_in_the_people_language() {
    let home = Home::new();
    home.write(
        "root/skills/pdf-main/SKILL.md",
        "---\nname: pdf\ndescription: Use this skill when: the user mentions PDFs.\n---\nBody.\n",
    );
    home.write("root/skills/notes/SKILL.md", &skill("notes", &[]));
    let skills = listed(&home, "zh").await;
    let pdf = named(&skills, "pdf");
    let codes: Vec<&str> = pdf["warnings"]
        .as_array()
        .unwrap_or_else(|| panic!("{pdf}"))
        .iter()
        .filter_map(|warning| warning["code"].as_str())
        .collect();
    assert_eq!(
        codes,
        ["skill_yaml_lenient", "skill_name_mismatch"],
        "{pdf}"
    );
    assert!(
        pdf["warnings"][1]["message"]
            .as_str()
            .is_some_and(|said| said.contains("使用 name 中写的名字 pdf")),
        "照连接的语言：{pdf}"
    );
    assert!(named(&skills, "notes").get("warnings").is_none());

    let core = home.core_configured(&Script::new([]), Some(home.root.path().to_path_buf()), &[]);
    let mut client = Client::connect(core);
    client.hello().await;
    let checked = client.call("c", "check", json!({})).await;
    let found: Vec<&str> = checked["result"]["problems"]
        .as_array()
        .unwrap_or_else(|| panic!("{checked}"))
        .iter()
        .filter(|problem| problem["kind"] == "skill")
        .filter_map(|problem| problem["code"].as_str())
        .collect();
    assert_eq!(
        found,
        ["skill_yaml_lenient", "skill_name_mismatch"],
        "{checked}"
    );
}

/// 别的目录里的技能（施工 PT-2 中、PT-2 外）：配置关着的（出厂）不列；开着的照目录表的先后列出来，`from` 是 `agents`、`dir` 是
/// 配置里写的目录，不带包；同名的照 Miyu 自己的，别的目录之间先列的赢。
#[tokio::test]
async fn skills_in_other_folders_are_listed_only_when_turned_on() {
    let home = Home::new();
    home.write("root/skills/notes/SKILL.md", &skill("notes", &[]));
    home.write_elsewhere(".agents/skills", "notes", "Elsewhere.");
    home.write_elsewhere(".agents/skills", "pdf", "Shared.");
    home.write_elsewhere("first", "pdf", "First.");
    home.write_elsewhere("first", "todo", "First.");
    let list = || async {
        let mut client = Client::connect(home.core_elsewhere(&Script::new([]), Default::default()));
        client.hello().await;
        let reply = client.call("s", "skill.list", json!({})).await;
        reply["result"]["skills"]
            .as_array()
            .unwrap_or_else(|| panic!("{reply}"))
            .clone()
    };
    let names = |skills: &[Value]| -> Vec<String> {
        skills
            .iter()
            .filter(|one| one["from"] != "shipped")
            .map(|one| one["name"].as_str().unwrap_or_default().to_string())
            .collect()
    };
    assert_eq!(names(&list().await), ["notes"], "出厂关着");

    home.write("etc/config.toml", "[skills.external]\nenabled = true\n");
    let skills = list().await;
    assert_eq!(
        names(&skills),
        ["notes", "pdf"],
        "出厂的目录表：~/.agents/skills"
    );
    let pdf = named(&skills, "pdf");
    assert_eq!(pdf["from"], "agents", "{pdf}");
    assert_eq!(pdf["dir"], "~/.agents/skills", "{pdf}");
    assert!(pdf.get("package").is_none(), "{pdf}");
    assert!(
        pdf["path"].as_str().is_some_and(|path| path
            .replace('\\', "/")
            .ends_with(".agents/skills/pdf/SKILL.md")),
        "{pdf}"
    );
    let notes = named(&skills, "notes");
    assert_eq!(notes["from"], "home", "同名的照自己放的");
    assert!(notes.get("dir").is_none(), "{notes}");

    home.write(
        "etc/config.toml",
        "[skills.external]\nenabled = true\ndirs = [\"~/first\", \"~/.agents/skills\", \"relative\"]\n",
    );
    let skills = list().await;
    assert_eq!(names(&skills), ["notes", "pdf", "todo"]);
    assert_eq!(named(&skills, "pdf")["dir"], "~/first", "先列的目录赢");
    assert_eq!(named(&skills, "todo")["dir"], "~/first");
}
