//! `miyu upgrade --check`（施工 UP-6）：只看不升。说现在、最新、谁装的、能不能自己升、要敲的命令；不验签名、不下包，没有公钥、
//! 认不出系统也照样看；还没有正式版的当没有新版。

use super::*;

fn check(json: bool) -> Upgrade {
    Upgrade {
        prerelease: false,
        yes: false,
        check: true,
        format: if json {
            crate::Format::Json
        } else {
            crate::Format::Text
        },
        reopen: false,
        rollback: false,
    }
}

#[test]
fn a_newer_release_is_reported_with_how_to_get_it() {
    let mut setup = Setup::new("check", "1.0.0");
    // 只看不升：不要公钥。
    setup.keys.clear();
    let (said, steps, asked) = run(&setup, check(true), "0.9.0", "miyu 1.0.0", Answer::No);
    let Said::Checked(checked) = &said else {
        panic!("{said:?}")
    };
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&checked.json_line()).unwrap(),
        serde_json::json!({
            "current": "0.9.0",
            "latest": "1.0.0",
            "channel": "script",
            "self": true,
            "command": "miyu upgrade",
        })
    );
    assert_eq!(said.code(), 0);
    assert!(steps.is_empty(), "不下");
    assert_eq!(asked, 0, "不问");
    assert!(
        !setup.asked_for("SHA256SUMS.sig") && !setup.asked_for(".tar.gz"),
        "不验签名、不下包"
    );
    untouched(&setup);
}

#[test]
fn up_to_date_package_managers_and_unmarked_installs_are_reported_too() {
    let line = |setup: &Setup, current: &str| {
        let (said, _, _) = run(setup, check(true), current, "", Answer::No);
        let Said::Checked(checked) = said else {
            panic!("{said:?}")
        };
        serde_json::from_str::<serde_json::Value>(&checked.json_line()).unwrap()
    };
    let setup = Setup::new("check-same", "1.0.0");
    let same = line(&setup, "1.0.0");
    assert_eq!(
        (same["latest"].is_null(), same["current"].as_str()),
        (true, Some("1.0.0"))
    );

    setup
        .scratch
        .put("install/install.toml", "channel = \"aur\"\n");
    let aur = line(&setup, "0.9.0");
    assert_eq!(
        (
            aur["channel"].as_str(),
            aur["self"].as_bool(),
            aur["command"].as_str()
        ),
        (Some("aur"), Some(true), Some("miyu upgrade"))
    );

    fs::remove_file(setup.dir.join("install.toml")).unwrap();
    let unmarked = line(&setup, "0.9.0");
    assert_eq!(unmarked["latest"].as_str(), Some("1.0.0"));
    assert!(unmarked["channel"].is_null() && unmarked["command"].is_null());
    assert_eq!(unmarked["self"].as_bool(), Some(false));

    let mut setup = Setup::new("check-pre", "1.0.0-rc.1");
    setup.tags(&["v1.0.0-rc.1"]);
    assert!(
        line(&setup, "0.9.0")["latest"].is_null(),
        "还没有正式版的当没有新版"
    );
}

#[test]
fn a_check_that_cannot_reach_github_says_so_and_text_reads_for_people() {
    let mut setup = Setup::new("check-net", "1.0.0");
    setup.answer("releases.atom", Err(NetError::Status(429)));
    let (said, _, _) = run(&setup, check(true), "0.9.0", "", Answer::No);
    assert_eq!(said, Said::Net(NetError::Status(429)));

    let setup = Setup::new("check-text", "1.0.0");
    let (said, _, _) = run(&setup, check(false), "0.9.0", "", Answer::No);
    let lines = crate::language::Language::English.upgrade(&said);
    assert_eq!(
        lines,
        [
            "Miyu 1.0.0 is available (this is 0.9.0)",
            "hint: run 'miyu upgrade' to upgrade"
        ]
    );
}
