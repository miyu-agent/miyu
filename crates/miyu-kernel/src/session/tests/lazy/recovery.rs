//! 按意图检索和调用出错后的恢复（施工 LL-8）。

use super::*;

#[test]
fn rediscovery_ranks_related_forms_without_matching_unrelated_prefixes() {
    let mut p = directory();
    p.deferred.clear();
    for (name, description) in [
        ("get_failed_test", "Read failing test trace"),
        ("get_ci_run", "Read CI run and failure references"),
        ("get_contract", "Published API contract"),
        ("get_issue", "Read issue and linked CI run by ticket key"),
        ("failover", "Read failingover"),
        ("build", "Building releases"),
    ] {
        p.deferred.insert(
            name.into(),
            ToolSpec {
                name: name.into(),
                description: description.into(),
                parameters: p.tools["read"].parameters.clone(),
            },
        );
    }
    let names = |query| {
        crate::session::lazy::search::lookup(
            &p.deferred,
            &serde_json::json!({"query":query}).to_string(),
        )
        .unwrap()
        .into_iter()
        .map(|spec| spec.name.as_str())
        .collect::<Vec<_>>()
    };
    let found = names("project integration issue tracker tickets CI failure contract API");
    assert!(found.contains(&"get_failed_test"));
    assert_eq!(found.len(), 4);
    assert_eq!(names("failure"), ["get_ci_run", "get_failed_test"]);
    assert_eq!(names("failures").len(), 2);
    assert_eq!(names("builds"), ["build"]);
    assert_eq!(names("get_failed_test"), ["get_failed_test"]);
    assert!(names("failo").is_empty());
}

#[test]
fn rediscovery_suggests_an_exact_query_but_does_not_authorize_it() {
    let mut p = directory();
    let mut spec = p.deferred["read"].clone();
    spec.name = "get_patch".into();
    p.tools.insert(spec.name.clone(), p.tools["read"].clone());
    p.deferred.insert(spec.name.clone(), spec);
    let mut s = ready_with(p);
    call_tools(&mut s, 5, &[("plugin_search", r#"{"query":"read"}"#)]);
    s.handle(stored(8));
    call_tools(&mut s, 8, &[("read", "{}")]);
    allowing(&mut s, stored(10));
    let receipt = s.handle(done(call(9, 1), r#"{"patch":"private-id"}"#));
    assert_eq!(result_of(&appended_events(&receipt)[0]).1, ToolStatus::Ok);
    s.handle(stored(11));
    call_tools(&mut s, 11, &[("read", r#"{"path":"private-id"}"#)]);
    allowing(&mut s, stored(13));
    let mut failure = done(call(12, 1), "Missing");
    if let Input::ToolDone { error, .. } = &mut failure {
        *error = true;
    }
    let actions = s.handle(failure);
    assert!(runs(&actions).is_empty());
    let events = appended_events(&actions);
    let Body::ToolResult(result) = &events[0].body else {
        panic!()
    };
    assert_eq!(result.status, ToolStatus::Error);
    let [Block::Text(error), Block::Text(hint)] = result.blocks.as_slice() else {
        panic!("{result:?}")
    };
    assert_eq!(error.text, "Missing");
    assert!(hint.text.contains("get_patch"));
    assert!(!hint.text.contains("private-id"));
    s.handle(stored(14));
    let events = appended_events(&call_tools(
        &mut s,
        14,
        &[
            ("get_patch", "{}"),
            ("plugin_search", r#"{"query":"get_patch"}"#),
        ],
    ));
    assert_eq!(result_of(&events[2]).1, ToolStatus::Error);
    assert_eq!(result_of(&events[3]).1, ToolStatus::Ok);
    s.handle(stored(18));
    call_tools(&mut s, 18, &[("get_patch", "{}")]);
    assert_eq!(runs(&allowing(&mut s, stored(20)))[0].1, "get_patch");
}

#[test]
fn only_failed_discovered_reads_get_a_hint() {
    for (name, args, stopped, hint) in [
        ("read", "{}".into(), false, true),
        ("read", "{}".into(), true, false),
        ("write", r#"{"path":"log"}"#.into(), false, false),
        ("plugin_invoke", invoke("read", "{}"), false, false),
        ("ask_user", "{}".into(), false, false),
    ] {
        let mut s = ready();
        call_tools(&mut s, 5, &[("plugin_search", r#"{"query":"read,write"}"#)]);
        s.handle(stored(8));
        call_tools(&mut s, 8, &[(name, &args)]);
        assert_eq!(runs(&allowing(&mut s, stored(10))).len(), 1);
        let mut failure = done(call(9, 1), "Missing");
        if let Input::ToolDone {
            error,
            stopped: cancelled,
            ..
        } = &mut failure
        {
            *cancelled = stopped;
            *error = true;
        }
        let events = appended_events(&s.handle(failure));
        let Body::ToolResult(result) = &events[0].body else {
            panic!()
        };
        assert_eq!(result.blocks.len(), if hint { 2 } else { 1 }, "{name}");
        if hint {
            let Block::Text(text) = &result.blocks[1] else {
                panic!()
            };
            assert!(!text.text.contains("query"));
        }
    }
}

#[test]
fn rediscovery_does_not_guess_from_ambiguous_fields_or_repeat_private_text() {
    for prior in [
        r#"{"patch":"a","another":"a"}"#,
        r#"{"patch":"other"}"#,
        r#"{"write":"a"}"#,
        r#"{"patch\nprivate":"a"}"#,
        r#"{"patch":{"nested":"a"}}"#,
        "private",
    ] {
        let mut p = directory();
        let mut spec = p.deferred["read"].clone();
        spec.name = "get_patch".into();
        p.tools.insert(spec.name.clone(), p.tools["read"].clone());
        p.deferred.insert(spec.name.clone(), spec);
        let mut s = ready_with(p);
        call_tools(&mut s, 5, &[("plugin_search", r#"{"query":"read"}"#)]);
        s.handle(stored(8));
        call_tools(&mut s, 8, &[("read", "{}")]);
        allowing(&mut s, stored(10));
        s.handle(done(call(9, 1), prior));
        s.handle(stored(11));
        call_tools(&mut s, 11, &[("read", r#"{"path":"a"}"#)]);
        allowing(&mut s, stored(13));
        let mut failure = done(call(12, 1), "Missing");
        if let Input::ToolDone { error, .. } = &mut failure {
            *error = true;
        }
        let events = appended_events(&s.handle(failure));
        let Body::ToolResult(result) = &events[0].body else {
            panic!()
        };
        let Block::Text(hint) = &result.blocks[1] else {
            panic!()
        };
        assert!(
            !hint.text.contains("query") && !hint.text.contains("private"),
            "{prior}"
        );
    }
}
