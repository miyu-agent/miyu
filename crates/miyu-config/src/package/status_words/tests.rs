//! `[status_words]` 的读法（施工 RW-1）：只带它的是 `bundle`、外观包以外都能带；每一档都加的和分档的；每种写错报哪个代码。

use std::collections::BTreeMap;

use crate::package::{Code, PackageKind, StatusTier, StatusWords, read};

/// `[package]` 一张。
const HEAD: &str = "[package]\nname = { en = \"Words\" }\n";

fn manifest(tables: &str) -> String {
    format!("{HEAD}\n{tables}")
}

/// 读错了的：代码、第几行、说的哪一格。
fn wrong(tables: &str) -> (Code, Option<usize>, String) {
    let problem = read(&manifest(tables)).expect_err("应该读不成");
    (problem.code, problem.line, problem.detail)
}

fn list(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

#[test]
fn a_words_only_package_is_a_bundle_with_both_writings() {
    let text = manifest(
        "[status_words]\nzh = [\" 喵 \", \"汪\"]\nen = [\"Meow\"]\n\n[[status_words.tiers]]\nafter = 30\nzh = [\"还在想\"]\n\n[[status_words.tiers]]\nafter = 0\nja = [\"考え中\"]\n",
    );
    let manifest = read(&text).unwrap_or_else(|problem| panic!("{problem:?}"));
    assert_eq!(manifest.kind, PackageKind::Bundle);
    let every: BTreeMap<String, Vec<String>> = [
        ("en".to_string(), list(&["Meow"])),
        ("zh".to_string(), list(&["喵", "汪"])),
    ]
    .into();
    assert_eq!(
        manifest.status_words,
        Some(StatusWords {
            every,
            tiers: vec![
                StatusTier {
                    after: 30,
                    words: [("zh".to_string(), list(&["还在想"]))].into(),
                },
                StatusTier {
                    after: 0,
                    words: [("ja".to_string(), list(&["考え中"]))].into(),
                },
            ],
        })
    );
    assert_eq!(read(HEAD).expect("读得成").status_words, None);
}

#[test]
fn every_kind_but_a_theme_carries_words() {
    let words = "\n[status_words]\nzh = [\"喵\"]\n";
    for (kind, program) in [
        (
            PackageKind::Process,
            "protocol = [1, 1]\n\n[command]\nname = \"cat\"\nprogram = \"miyu-cat\"\nabout = { en = \"Cat\" }\n\n[process]\n",
        ),
        (PackageKind::Ui, "protocol = [1, 1]\n\n[ui]\n"),
        (PackageKind::Mascot, "\n[mascot]\nmodel = \"m.json\"\n"),
    ] {
        let text = format!("{HEAD}{program}{words}");
        let manifest = read(&text).unwrap_or_else(|problem| panic!("{kind:?}：{problem:?}"));
        assert_eq!(manifest.kind, kind);
        assert!(manifest.status_words.is_some());
    }
    let (code, _, detail) = wrong("[theme.web]\ndir = \"look\"\n\n[status_words]\nzh = [\"喵\"]\n");
    assert_eq!((code, detail.as_str()), (Code::WrongKind, "[status_words]"));
}

#[test]
fn each_mistake_says_its_code_line_and_key() {
    let long = format!("[status_words]\nzh = [\"{}\"]\n", "长".repeat(41));
    let many = format!("[status_words]\nen = [{}]\n", vec!["\"w\""; 101].join(", "));
    let cases: Vec<(String, Code, usize, &str)> = vec![
        (
            "[status_words]\n".into(),
            Code::BadStatusWords,
            4,
            "status_words",
        ),
        (
            "[status_words]\nzh = []\n".into(),
            Code::BadStatusWords,
            4,
            "status_words",
        ),
        (
            "[status_words]\nfr = [\"x\"]\n".into(),
            Code::UnknownKey,
            5,
            "status_words.fr",
        ),
        (
            "[status_words]\nzh = \"喵\"\n".into(),
            Code::NotTexts,
            5,
            "status_words.zh",
        ),
        (
            "[status_words]\nzh = [\"  \"]\n".into(),
            Code::BadStatusWords,
            5,
            "status_words.zh",
        ),
        (long, Code::BadStatusWords, 5, "status_words.zh"),
        (many, Code::BadStatusWords, 5, "status_words.en"),
        (
            "[[status_words.tiers]]\nzh = [\"喵\"]\n".into(),
            Code::MissingKey,
            0,
            "status_words.tiers.after",
        ),
        (
            "[[status_words.tiers]]\nafter = -1\nzh = [\"喵\"]\n".into(),
            Code::BadStatusWords,
            5,
            "status_words.tiers.after",
        ),
        (
            "[[status_words.tiers]]\nafter = 3\nzh = [\"a\"]\n\n[[status_words.tiers]]\nafter = 3\nzh = [\"b\"]\n"
                .into(),
            Code::BadStatusWords,
            9,
            "status_words.tiers.after",
        ),
        (
            "[[status_words.tiers]]\nafter = 3\nwords = [\"a\"]\n".into(),
            Code::UnknownKey,
            6,
            "status_words.tiers.words",
        ),
    ];
    for (tables, code, line, detail) in cases {
        let line = (line > 0).then_some(line);
        assert_eq!(wrong(&tables), (code, line, detail.to_string()), "{tables}");
    }
}
