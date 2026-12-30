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
