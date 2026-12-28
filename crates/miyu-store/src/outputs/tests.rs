//! 太长的输出存盘（施工 SO-1）：只有本人能读、名字撞了换一个、一份的上限切在字后面、丢掉的不留半份、一共的上限和时限从最旧的删起、
//! 会话删了跟着删、数据根不在了不建回来。

use std::time::Duration;

use super::*;
use crate::test_support::Scratch;

const SESSION: &str = "01a12f08-e382-70dc-942b-5deddc48d4da";
const OTHER: &str = "01a12f08-e382-70dc-942b-5deddc48d4db";

fn session(text: &str) -> SessionId {
    SessionId::parse(text).expect("合写法")
}

fn at(scratch: &Scratch, name: &str) -> PathBuf {
    let root = DataRoot::at(scratch.path().to_path_buf());
    place(&root, &session(SESSION), name)
}

fn files(scratch: &Scratch) -> Vec<String> {
    let mut names: Vec<String> = stored(&scratch.path().join("var/tmp"), PREFIX)
        .map(|(path, _)| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_saved_text_is_whole_private_and_never_overwrites() {
    let scratch = Scratch::new();
    let place = at(&scratch, "call_4_1");
    let first = save(&place, "一二三\n").expect("存得了");
    assert_eq!((first.chars, first.whole), (4, true));
    assert!(first.path.is_absolute());
    let second = save(&place, "again").expect("名字撞了换一个");
    assert_ne!(first.path, second.path);
    assert_eq!(fs::read_to_string(&first.path).unwrap(), "一二三\n");
    assert_eq!(fs::read_to_string(&second.path).unwrap(), "again");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&first.path), 0o600);
        assert_eq!(mode(first.path.parent().unwrap()), 0o700);
    }
}

#[test]
fn writing_stops_at_the_limit_after_a_whole_character() {
    let scratch = Scratch::new();
    let mut output = Output::create_within(&at(&scratch, "big"), 7, TOTAL).unwrap();
    output.write("一二").unwrap();
    output.write("三四").unwrap();
    output.write("a").unwrap();
    let saved = output.finish().unwrap();
    assert_eq!((saved.chars, saved.whole), (2, false), "之后的都不写");
    assert_eq!(fs::read_to_string(saved.path).unwrap(), "一二");
}

#[test]
fn a_dropped_output_leaves_nothing_and_a_removed_one_has_no_path() {
    let scratch = Scratch::new();
    let mut output = Output::create(&at(&scratch, "half")).unwrap();
    output.write("half").unwrap();
    assert_eq!(files(&scratch).len(), 1);
    drop(output);
    assert!(files(&scratch).is_empty());
    let output = Output::create(&at(&scratch, "gone")).unwrap();
    if fs::remove_file(&output.path).is_ok() {
        assert_eq!(output.finish(), None);
    }
}

#[test]
fn room_is_made_from_the_oldest_and_the_stale_go_first() {
    let scratch = Scratch::new();
    let now = SystemTime::now();
    let old = |name: &str, age: Duration| {
        let saved = save(&at(&scratch, name), "0123456789").unwrap();
        let file = OpenOptions::new().write(true).open(saved.path).unwrap();
        file.set_modified(now - age).unwrap();
    };
    let hour = Duration::from_secs(3600);
    old("a", hour);
    old("b", 3 * hour);
    old("c", 2 * hour);
    let dir = scratch.path().join("var/tmp");
    fs::write(dir.join("someone-else"), vec![0; 100]).unwrap();
    make_room(&dir, 30, now);
    assert_eq!(files(&scratch).len(), 3, "正好不删");
    make_room(&dir, 25, now);
    let left = files(&scratch);
    assert_eq!(left.len(), 2);
    assert!(
        !left.iter().any(|name| name.ends_with("-b.txt")),
        "最旧的先走"
    );
    make_room(&dir, 100, now + STALE_VAR_TMP);
    assert!(files(&scratch).is_empty(), "放过了时限的都删");
    assert!(dir.join("someone-else").exists(), "别人的不碰");
}

#[test]
fn deleting_a_session_takes_only_its_own() {
    let scratch = Scratch::new();
    let root = DataRoot::at(scratch.path().to_path_buf());
    save(&place(&root, &session(SESSION), "x"), "x").unwrap();
    let other = save(&place(&root, &session(OTHER), "x"), "x").unwrap();
    let dir = root.session_dir(&session(SESSION));
    fs::create_dir_all(&dir).unwrap();
    let at = miyu_kernel::time::Timestamp::parse("2026-12-29T00:00:00.000Z").unwrap();
    crate::trash::discard(&root, &session(SESSION), at).expect("删得了");
    assert_eq!(files(&scratch).len(), 1);
    assert!(other.path.exists());
}

#[test]
fn a_missing_data_root_is_not_made_again() {
    let scratch = Scratch::bare();
    assert!(save(&at(&scratch, "x"), "x").is_err());
    assert!(!scratch.path().exists());
}

/// `var/tmp/` 换成了链接的不存，更不顺着它清外面的。
#[cfg(unix)]
#[test]
fn nothing_goes_through_a_linked_directory() {
    let scratch = Scratch::new();
    let place = at(&scratch, "call_4_1");
    let dir = place.parent().unwrap();
    let outside = scratch.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("output-mine.txt"), "人自己的").unwrap();
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    drop(fs::remove_dir_all(dir));
    std::os::unix::fs::symlink(&outside, dir).unwrap();
    assert!(save(&place, "x").is_err());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
}
