//! 按需加载开关（施工 LL-1，蓝图 `presets.md`）：读法、叠层和预设指纹。

use super::{Code, read};

#[test]
fn lazy_switches_overlay_by_plugin() {
    let lower = read("[lazy]\nmcp-search = true\nmy-package = true\n").unwrap();
    let upper = read("[lazy]\nmcp-search = false\n").unwrap();
    let expected = read("[lazy]\nmy-package = true\nmcp-search = false\n").unwrap();
    assert_eq!(upper.over(lower), expected);
}

#[test]
fn lazy_problems_point_to_the_key() {
    for (text, code, detail) in [
        ("[lazy]\nSearch = true\n", Code::BadSoftware, "lazy.Search"),
        ("[lazy]\nmcp-search = 1\n", Code::NotBool, "lazy.mcp-search"),
    ] {
        let problem = read(text).unwrap_err();
        assert_eq!((problem.code, problem.line), (code, Some(2)));
        assert_eq!(problem.detail, detail);
    }
}

#[test]
fn lazy_switches_change_the_digest_only_when_written() {
    let base = "[features]\nfiles = true\n\n[limits]\nunattended_steps = 5\n";
    let plain = read(base).unwrap();
    let empty = read(&format!("{base}\n[lazy]\n")).unwrap();
    let enabled = read(&format!("{base}\n[lazy]\nmcp-search = true\n")).unwrap();
    let disabled = read(&format!("{base}\n[lazy]\nmcp-search = false\n")).unwrap();
    assert_eq!(empty.digest(), plain.digest());
    assert_ne!(enabled.digest(), plain.digest());
    assert_ne!(enabled.digest(), disabled.digest());
}

#[test]
fn automatic_switches_layer_without_reserving_package_names() {
    let lower =
        read("[preset]\nauto_lazy = true\nlazy_skills = false\n[lazy]\nskills = true").unwrap();
    let upper = read("[preset]\nlazy_skills = true").unwrap();
    let expected =
        read("[preset]\nauto_lazy = true\nlazy_skills = true\n[lazy]\nskills = true").unwrap();
    assert_ne!(expected.digest(), lower.digest());
    assert_eq!(upper.over(lower), expected);
    assert_ne!(
        read("[preset]\nauto_lazy = true").unwrap().digest(),
        read("").unwrap().digest()
    );
    assert_eq!(
        read("[preset]\nauto_lazy = 1").unwrap_err().code,
        Code::NotBool
    );
}

#[test]
fn lazy_tool_switches_overlay_and_change_the_digest() {
    let plain = read("[preset]\nauto_lazy = true\n[lazy]\nmcp-search = false").unwrap();
    let empty = read("[lazy_tools]\n").unwrap();
    let lower = read("[lazy_tools]\nmcp__search__Query = true\nother = true").unwrap();
    let upper = read("[lazy_tools]\nmcp__search__Query = false").unwrap();
    let expected = read("[lazy_tools]\nmcp__search__Query = false\nother = true").unwrap();
    assert_eq!(empty.over(plain.clone()).digest(), plain.digest());
    assert_ne!(lower.digest(), expected.digest());
    let digest = lower.clone().over(plain.clone()).digest();
    assert_ne!(digest, plain.digest());
    assert_ne!(digest, lower.digest());
    assert_eq!(upper.over(lower), expected);
}

#[test]
fn lazy_tool_switches_report_invalid_names_and_values() {
    for (text, code, detail) in [
        (
            "[lazy_tools]\n'bad name' = true",
            Code::BadTool,
            "lazy_tools.bad name",
        ),
        ("[lazy_tools]\nquery = 2", Code::NotBool, "lazy_tools.query"),
    ] {
        let problem = read(text).unwrap_err();
        assert_eq!((problem.code, problem.line), (code, Some(2)));
        assert_eq!(problem.detail, detail);
    }
}

#[test]
fn only_automatic_candidates_follow_frequency() {
    use crate::LazyGroup;
    let file = read("[preset]\nauto_lazy = true\n[lazy]\npick = true\nskip = false").unwrap();
    for frequent in [true, false] {
        assert_eq!(
            file.lazy_group("pick".into(), frequent),
            Some(LazyGroup::Group("pick".into()))
        );
        assert_eq!(file.lazy_group("skip".into(), frequent), None);
        assert_eq!(
            file.lazy_group("other".into(), frequent),
            (!frequent).then(|| LazyGroup::Automatic {
                group: "other".into()
            })
        );
    }
}
