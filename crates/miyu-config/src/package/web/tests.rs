//! `[web]` 的读法（施工 WB-2）：外观包以外的种类都能带、只带它的是 `bundle`，外观包写了报 `wrong_kind`，每种写错报哪个代码。

use crate::package::{Code, PackageKind, read};

/// `[package]` 一张。
const HEAD: &str = "[package]\nname = { en = \"Clock\" }\n";

/// 每种能带网页部分的包：种类和程序那几张表（接在 `[package]` 后面）。
const KINDS: [(PackageKind, &str); 6] = [
    (PackageKind::Bundle, ""),
    (
        PackageKind::Process,
        "protocol = [1, 1]\n\n[command]\nname = \"clock\"\nprogram = \"miyu-clock\"\nabout = { en = \"Clock\" }\n\n[process]\n",
    ),
    (PackageKind::Builtin, "protocol = [1, 1]\n\n[builtin]\n"),
    (
        PackageKind::Worker,
        "protocol = [1, 1]\n\n[worker]\nprogram = \"miyu-clock\"\n",
    ),
    (PackageKind::Ui, "protocol = [1, 1]\n\n[ui]\n"),
    (PackageKind::Mascot, "\n[mascot]\nmodel = \"m.json\"\n"),
];

/// 一份只带 `[package]` 和 `tables` 的清单。
fn manifest(tables: &str) -> String {
    format!("{HEAD}\n{tables}")
}

/// 读错了的：代码、第几行、说的哪一格。
fn wrong(tables: &str) -> (Code, Option<usize>, String) {
    let problem = read(&manifest(tables)).expect_err("应该读不成");
    (problem.code, problem.line, problem.detail)
}

#[test]
fn every_kind_but_a_theme_carries_a_web_part() {
    for (kind, program) in KINDS {
        let text = format!("{HEAD}{program}\n[web]\ndir = \"site/web\"\n");
        let manifest = read(&text).unwrap_or_else(|problem| panic!("{kind:?}：{problem:?}"));
        assert_eq!(manifest.kind, kind, "{text}");
        assert_eq!(manifest.web.as_deref(), Some("site/web"), "{text}");
    }
    // 写成行内表的同样认（顶层的键要写在第一张表前面）；没写的没有。
    let inline = read(&format!("web = {{ dir = \"web\" }}\n\n{HEAD}")).expect("读得成");
    assert_eq!(
        (inline.kind, inline.web.as_deref()),
        (PackageKind::Bundle, Some("web"))
    );
    assert_eq!(read(HEAD).expect("读得成").web, None);
}

#[test]
fn a_theme_uses_its_own_table_not_web() {
    let (code, line, detail) = wrong("[theme.web]\ndir = \"look\"\n\n[web]\ndir = \"web\"\n");
    assert_eq!(
        (code, line, detail.as_str()),
        (Code::WrongKind, Some(7), "[web]")
    );
}

#[test]
fn each_mistake_says_its_code_line_and_key() {
    let cases: [(&str, Code, usize, &str); 7] = [
        ("[web]\ndir = \"/web\"\n", Code::BadWebDir, 5, "web.dir"),
        ("[web]\ndir = \"a/../web\"\n", Code::BadWebDir, 5, "web.dir"),
        ("[web]\ndir = \"\"\n", Code::BadWebDir, 5, "web.dir"),
        ("[web]\ndir = \"a\\\\b\"\n", Code::BadWebDir, 5, "web.dir"),
        ("[web]\ndir = 1\n", Code::BadWebDir, 5, "web.dir"),
        ("[web]\n", Code::MissingKey, 4, "web.dir"),
        (
            "[web]\nfile = \"index.js\"\n",
            Code::UnknownKey,
            5,
            "web.file",
        ),
    ];
    for (tables, code, line, detail) in cases {
        assert_eq!(
            wrong(tables),
            (code, Some(line), detail.to_string()),
            "{tables}"
        );
    }
    // 写成一个字的不是表：顶层的键要写在第一张表前面。
    let problem = read(&format!("web = \"web\"\n\n{HEAD}")).expect_err("不是表");
    assert_eq!(
        (problem.code, problem.line, problem.detail.as_str()),
        (Code::NotATable, Some(1), "web")
    );
}
