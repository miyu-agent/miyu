use super::*;

/// 照 `run/` 认：没在跑的不看；记下的版本不比自己旧的不看；比自己旧、没记、读不懂的要握手。
#[test]
fn only_a_core_that_may_be_older_is_looked_at() {
    let own = env!("CARGO_PKG_VERSION");
    let version = |text: &str| Published::Version(text.to_string());
    assert!(!maybe_older(&Published::Nothing));
    assert!(!maybe_older(&version(own)), "同版不动");
    assert!(!maybe_older(&version("9999.0.0")), "比自己新的不动");
    assert!(maybe_older(&version("2000.1.0")));
    assert!(
        maybe_older(&version(&format!("{own}-rc.1"))),
        "同号的预发布比正式版旧"
    );
    assert!(maybe_older(&version("not a version")), "读不懂的握手确认");
    assert!(maybe_older(&Published::Unknown), "这一版以前的核心不写");
}

/// 比版本照 semver：读不懂的没有。
#[test]
fn versions_are_compared_as_semver() {
    assert_eq!(compared(env!("CARGO_PKG_VERSION")), Some(Ordering::Equal));
    assert_eq!(compared("2000.1.0"), Some(Ordering::Less));
    assert_eq!(compared("9999.0.0-rc.1"), Some(Ordering::Greater));
    assert_eq!(compared(""), None);
    assert_eq!(compared("v1"), None);
}
