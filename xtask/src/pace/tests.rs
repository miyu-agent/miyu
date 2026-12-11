//! 快慢的登记（施工 CB-1）：两边都没写的报红；登记两遍、两边都写、登记了代码里没有的、没写理由的都报；对得上的没问题。

use super::*;

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

const TABLE: &str =
    "[[quick]]\nwhy = \"读内存里的表\"\nmethods = [\"session.list\", \"secret.list\"]\n";

#[test]
fn every_served_method_with_a_home_has_no_problems() {
    let (quick, problems) = groups(TABLE);
    assert!(problems.is_empty(), "{problems:?}");
    let later = named("match m { \"kb.reindex\" => x }\n#[cfg(test)]\n\"no.counted\"");
    assert_eq!(later, set(&["kb.reindex"]));
    let served = set(&["kb.reindex", "secret.list", "session.list"]);
    assert!(compare(&served, &later, &quick).is_empty());
}

#[test]
fn a_new_method_in_neither_place_is_reported() {
    let (quick, _) = groups(TABLE);
    let served = set(&["kb.new_thing", "secret.list", "session.list"]);
    let problems = compare(&served, &BTreeSet::new(), &quick);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("kb.new_thing 没有归属"),
        "{problems:?}"
    );
}

#[test]
fn doubles_strays_and_missing_reasons_are_reported() {
    let text =
        format!("{TABLE}[[quick]]\nwhy = \" \"\nmethods = [\"session.list\", \"gone.away\", 3]\n");
    let (quick, problems) = groups(&text);
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems[0].contains("第 2 组没写 why"), "{problems:?}");
    assert!(
        problems[1].contains("session.list 登记了两遍"),
        "{problems:?}"
    );
    assert!(problems[2].contains("不是字符串"), "{problems:?}");
    let served = set(&["secret.list", "session.list"]);
    let found = compare(&served, &set(&["secret.list"]), &quick);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("gone.away 代码里没有分发"), "{found:?}");
    assert!(found[1].contains("secret.list 已经在"), "{found:?}");
}

#[test]
fn the_repository_has_no_problems() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let problems = check(&root);
    assert!(problems.is_empty(), "{problems:#?}");
}
