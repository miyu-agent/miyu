//! 版本目录（施工 UP-8）：`current` 换得过去、读得回来（Windows 上是真的目录联接）；挪成版本目录；只留两版；回退挑哪一版。

use super::*;
use crate::upgrade::swap::tests::Scratch;

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn current_is_switched_and_read_back() {
    let scratch = Scratch::new("releases-point");
    let top = scratch.0.join("install");
    scratch.put("install/releases/1.0.0/miyu", "one");
    scratch.put("install/releases/1.1.0/miyu", "two");
    assert_eq!(current(&top), None);
    point(&top, "1.0.0").unwrap();
    assert_eq!(current(&top).as_deref(), Some("1.0.0"));
    assert_eq!(fs::read_to_string(top.join("current/miyu")).unwrap(), "one");
    point(&top, "1.1.0").unwrap();
    assert_eq!(current(&top).as_deref(), Some("1.1.0"));
    assert_eq!(fs::read_to_string(top.join("current/miyu")).unwrap(), "two");
    assert_eq!(
        fs::read_to_string(top.join("releases/1.0.0/miyu")).unwrap(),
        "one",
        "只换链接，不动链过去的那一版"
    );
}

#[test]
fn a_release_is_placed_over_a_leftover_but_never_over_the_running_one() {
    let scratch = Scratch::new("releases-place");
    let top = scratch.0.join("install");
    let running = scratch.put("install/releases/1.0.0/miyu", "running");
    let running = running.parent().unwrap();
    scratch.put("install/releases/1.1.0/miyu", "leftover");
    scratch.put("stage/new/miyu", "new");
    let placed = place(&top, &scratch.0.join("stage/new"), "1.1.0", running).unwrap();
    assert_eq!(fs::read_to_string(placed.join("miyu")).unwrap(), "new");
    scratch.put("stage/again/miyu", "again");
    assert!(place(&top, &scratch.0.join("stage/again"), "1.0.0", running).is_err());
    assert_eq!(fs::read_to_string(running.join("miyu")).unwrap(), "running");
}

#[test]
fn only_the_kept_versions_and_the_running_one_stay() {
    let scratch = Scratch::new("releases-prune");
    let top = scratch.0.join("install");
    for name in ["0.8.0", "0.9.0", "1.0.0", "1.1.0", ".miyu-upgrade"] {
        scratch.put(&format!("install/releases/{name}/miyu"), name);
    }
    let running = top.join("releases/0.8.0");
    let left = prune(&top, &["1.1.0", "1.0.0"], &running);
    assert!(left.is_empty(), "{left:?}");
    let mut stayed: Vec<String> = fs::read_dir(top.join(RELEASES))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    stayed.sort();
    assert_eq!(stayed, [".miyu-upgrade", "0.8.0", "1.0.0", "1.1.0"]);
}

#[test]
fn the_previous_version_is_the_newest_older_one() {
    let scratch = Scratch::new("releases-previous");
    let top = scratch.0.join("install");
    for name in ["0.8.0", "0.9.0", "1.1.0", "notes"] {
        scratch.put(&format!("install/releases/{name}/miyu"), name);
    }
    assert_eq!(previous(&top, &version("1.0.0")), Some(version("0.9.0")));
    assert_eq!(previous(&top, &version("0.8.0")), None);
    tidy(&top);
    scratch.put("install/releases/.miyu-upgrade/x", "left");
    tidy(&top);
    assert!(!top.join("releases/.miyu-upgrade").exists());
}
