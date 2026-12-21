//! 看、恢复、手动清（施工 TRI-2）：照每个会话的第一条认父子、分好组，组长照删的时刻从新到旧；恢复从最深的挪起、组长最后，
//! 日志一个字节不变、`deleted_at` 没了；`sessions/` 里有同编号的整组不动；挪到一半出错组长还在，再来一次接着挪完；真删先留用量
//! 的底，留不了的停在那里；和过期清理互斥，等锁的时候没了的重新看。

use super::*;

/// 会话日志的第一条，父会话是 `parent`、场所是 `venue`，末尾带换行。
fn first(parent: Option<u32>, venue: &str) -> String {
    let parent = parent.map_or(String::new(), |n| {
        format!(r#","parent":"{}","depth":1"#, session(n))
    });
    format!(
        r#"{{"seq":1,"at":"2026-09-30T11:00:00.000Z","kind":"session.created","by":{{"kind":"person"}},"cause":"c1","body":{{"venue":"{venue}","policy":"sha256:97f5f58cebf9e368ddcc668976ce5da07ceb80c7be52ac6d4edcf2ac8a639894","permission":{{"level":"full","read_only":false}}{parent}}}}}"#
    ) + "\n"
}

/// 一次记了用量的请求，会话的第 2 条。
fn called() -> String {
    concat!(
        r#"{"seq":2,"at":"2026-09-30T11:01:00.000Z","kind":"model.called","by":{"kind":"kernel"},"body":{"seen":1,"endpoint":"deepseek","model":"deepseek-flash","messages":1,"usage":{"uncached":10,"cache_read":0,"cache_write":0,"output":1},"result":"ok"}}"#,
        "\n"
    )
    .to_string()
}

/// 回收处里放第 `n` 个会话：日志照 `log` 写，删的时刻写成 `deleted`（空的不写）。
fn binned(root: &DataRoot, n: u32, log: &str, deleted: &str) -> std::path::PathBuf {
    let dir = root.trashed_sessions().join(session(n).as_str());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("000000000001.jsonl"), log).unwrap();
    if !deleted.is_empty() {
        fs::write(dir.join(DELETED_AT), format!("{deleted}\n")).unwrap();
    }
    dir
}

/// 一家三代：1 派 2、2 派 3，一起删的。
fn family(root: &DataRoot) {
    let deleted = at(0).to_string();
    binned(root, 1, &first(None, "local"), &deleted);
    binned(root, 2, &first(Some(1), "local"), &deleted);
    binned(root, 3, &first(Some(2), "local"), &deleted);
}

fn ids(numbers: &[u32]) -> Vec<SessionId> {
    numbers.iter().map(|n| session(*n)).collect()
}

/// 这时各组的组长。
fn leaders(root: &DataRoot) -> Vec<SessionId> {
    let contents = Contents::read(root).unwrap();
    contents
        .leaders()
        .into_iter()
        .map(|one| one.session.clone())
        .collect()
}

#[test]
fn sessions_are_grouped_under_the_one_whose_parent_is_not_here() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    assert_eq!(leaders(&root), [], "还没有回收处");
    family(&root);
    // 4 早删、5 晚删；6 的父会话还在原处；7 说不清什么时候删的；8 比父会话早删，照样算父会话那一组。
    binned(&root, 4, &first(None, "local"), &at(-5000).to_string());
    binned(&root, 5, &first(None, "qq:group:1"), &at(5000).to_string());
    binned(&root, 6, &first(Some(99), "local"), &at(1000).to_string());
    binned(&root, 7, &first(None, "local"), "上星期二");
    binned(&root, 8, &first(Some(1), "local"), &at(-9000).to_string());
    // 认不出来的：第一条不是造会话的、日志一段都没有的；名字不合写法的不看。
    binned(&root, 9, "{\"seq\":1}\n", &at(0).to_string());
    fs::create_dir_all(root.trashed_sessions().join(session(10).as_str())).unwrap();
    fs::create_dir_all(root.trashed_sessions().join("便签")).unwrap();

    let contents = Contents::read(&root).unwrap();
    assert_eq!(
        leaders(&root),
        ids(&[5, 6, 1, 4, 7]),
        "删的时刻从新到旧，读不出的最后"
    );
    assert_eq!(
        contents.group(&session(1)),
        ids(&[1, 2, 8, 3]),
        "一层层往下"
    );
    assert_eq!(contents.group(&session(2)), ids(&[2, 3]));
    assert_eq!(contents.group(&session(9)), []);
    let leader = |n| {
        contents
            .leader_of(&session(n))
            .map(|one| one.session.clone())
    };
    assert_eq!(leader(3), Some(session(1)));
    assert_eq!(leader(6), Some(session(6)), "父会话不在回收处");
    assert_eq!(leader(9), None);
    let mut unread: Vec<_> = contents.unread.iter().map(|(id, _)| id.clone()).collect();
    unread.sort();
    assert_eq!(unread, ids(&[9, 10]));
    let five = contents.leader_of(&session(5)).unwrap();
    assert_eq!((five.venue.as_str(), five.confined), ("qq:group:1", false));
    assert_eq!(five.deleted_at, Some(at(5000)));
    assert_eq!(contents.leader_of(&session(7)).unwrap().deleted_at, None);
}

/// 日志坏了、父子绕成环的：不列、不死循环。
#[test]
fn a_ring_of_parents_ends() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    binned(&root, 1, &first(Some(2), "local"), &at(0).to_string());
    binned(&root, 2, &first(Some(1), "local"), &at(0).to_string());
    let contents = Contents::read(&root).unwrap();
    assert!(contents.leaders().is_empty());
    assert_eq!(contents.leader_of(&session(1)), None);
    assert_eq!(contents.group(&session(1)), ids(&[1, 2]));
}

#[test]
fn a_group_is_measured_with_everything_inside() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    family(&root);
    let dir = root.trashed_sessions().join(session(2).as_str());
    fs::create_dir_all(dir.join("attachments")).unwrap();
    fs::write(dir.join("attachments").join("截图 一.png"), [7; 1000]).unwrap();
    let stamp = at(0).to_string().len() + 1;
    let own = first(None, "local").len() + stamp;
    let child = first(Some(1), "local").len() + stamp + 1000;
    let measured = |numbers: &[u32]| bytes(&root, &ids(numbers)).unwrap();
    assert_eq!(measured(&[1]), own as u64);
    assert_eq!(measured(&[1, 2]), (own + child) as u64);
    assert_eq!(measured(&[42]), 0, "这时不在了的不算");
}

#[test]
fn a_group_comes_back_deepest_first_and_byte_for_byte() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    family(&root);
    let line = "{\"text\":\"删了又想要回来\"}\n";
    let log = first(None, "local") + line;
    let dir = binned(&root, 1, &log, &at(0).to_string());
    fs::create_dir_all(dir.join("attachments")).unwrap();
    fs::write(dir.join("attachments").join("截图 一.png"), "图的字节").unwrap();

    let group = Contents::read(&root).unwrap().group(&session(1));
    let mut order = Vec::new();
    let moved = restore(&root, &group, |one| {
        assert!(!root.session_dir(one).exists(), "先叫再挪");
        order.push(one.clone());
    })
    .unwrap();
    assert_eq!(moved, ids(&[1, 2, 3]), "它自己在最前");
    assert_eq!(order, ids(&[3, 2, 1]), "从最深的挪起");
    let back = root.session_dir(&session(1));
    assert_eq!(
        fs::read_to_string(back.join("000000000001.jsonl")).unwrap(),
        log
    );
    assert_eq!(
        fs::read_to_string(back.join("attachments").join("截图 一.png")).unwrap(),
        "图的字节"
    );
    for n in [1, 2, 3] {
        assert!(!root.session_dir(&session(n)).join(DELETED_AT).exists());
        assert!(!root.trashed_sessions().join(session(n).as_str()).exists());
    }
    assert!(matches!(
        restore(&root, &group, |_| ()),
        Err(RestoreError::Missing)
    ));
    discard(&root, &session(1), at(9000)).unwrap();
    assert_eq!(leaders(&root), ids(&[1]), "再删照样进得去");
}

#[test]
fn one_id_already_in_place_keeps_the_whole_group() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    family(&root);
    fs::create_dir_all(root.session_dir(&session(2))).unwrap();
    let group = Contents::read(&root).unwrap().group(&session(1));
    let mut called = 0;
    let refused = restore(&root, &group, |_| called += 1);
    assert!(
        matches!(&refused, Err(RestoreError::Exists(id)) if *id == session(2)),
        "{refused:?}"
    );
    assert_eq!(called, 0);
    for n in [1, 2, 3] {
        let dir = root.trashed_sessions().join(session(n).as_str());
        assert!(dir.join(DELETED_AT).exists(), "{n} 不动");
    }
    assert!(!root.session_dir(&session(3)).exists());
}

/// 挪到第二个出错：已经挪的说得出来，组长还在回收处、列得出来；挡路的没了再来一次，接着挪完。
#[test]
fn a_restore_that_stops_halfway_goes_on_the_next_time() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    family(&root);
    let group = Contents::read(&root).unwrap().group(&session(1));
    let in_the_way = root.session_dir(&session(2)).join("占着");
    let stopped = restore(&root, &group, |one| {
        if *one == session(2) {
            fs::create_dir_all(&in_the_way).unwrap();
        }
    });
    match stopped {
        Err(RestoreError::Io {
            session: at, moved, ..
        }) => {
            assert_eq!((at, moved), (session(2), ids(&[3])));
        }
        other => panic!("该停在第二个：{other:?}"),
    }
    assert!(root.session_dir(&session(3)).exists());
    assert_eq!(leaders(&root), ids(&[1]));
    fs::remove_dir_all(root.session_dir(&session(2))).unwrap();

    let group = Contents::read(&root).unwrap().group(&session(1));
    assert_eq!(group, ids(&[1, 2]));
    assert_eq!(restore(&root, &group, |_| ()).unwrap(), ids(&[1, 2]));
    assert_eq!(leaders(&root), []);
}

/// 看过以后子孙没了（等锁的时候清掉了）的，别的照样恢复；它自己没了的不算。
#[test]
fn what_is_gone_by_then_is_looked_at_again() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    family(&root);
    let group = Contents::read(&root).unwrap().group(&session(1));
    fs::remove_dir_all(root.trashed_sessions().join(session(3).as_str())).unwrap();
    assert_eq!(restore(&root, &group, |_| ()).unwrap(), ids(&[1, 2]));

    let another = Scratch::new();
    let other = root_in(&another);
    family(&other);
    let group = Contents::read(&other).unwrap().group(&session(1));
    fs::remove_dir_all(other.trashed_sessions().join(session(1).as_str())).unwrap();
    assert!(matches!(
        restore(&other, &group, |_| ()),
        Err(RestoreError::Missing)
    ));
    assert!(!other.session_dir(&session(3)).exists(), "一个都没挪");
    assert_eq!(remove_group(&other, &group, at(0)).unwrap(), 2);
    assert_eq!(remove_group(&other, &group, at(0)).unwrap(), 0);
}

#[test]
fn a_group_is_removed_after_its_usage_is_kept() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    family(&root);
    binned(&root, 1, &(first(None, "local") + &called()), "说不清");
    binned(&root, 3, &(first(Some(2), "local") + &called()), "");
    let group = Contents::read(&root).unwrap().group(&session(1));
    // `journal.jsonl` 写不进（占着它的是一个目录）：最深的就留不了底，一个都不删。
    fs::create_dir_all(root.journal_file()).unwrap();
    let stuck = remove_group(&root, &group, at(0)).unwrap_err();
    assert_eq!(
        (stuck.session, stuck.removed, stuck.left),
        (session(3), 0, 3)
    );
    assert_eq!(leaders(&root), ids(&[1]), "都还在");
    fs::remove_dir(root.journal_file()).unwrap();

    assert_eq!(remove_group(&root, &group, at(0)).unwrap(), 3);
    assert_eq!(fs::read_dir(root.trashed_sessions()).unwrap().count(), 0);
    let journal = fs::read_to_string(root.journal_file()).unwrap();
    let kept: Vec<&str> = journal.lines().collect();
    assert_eq!(kept.len(), 2, "没请求过的不写：{journal}");
    assert!(
        kept[0].contains(session(3).as_str()),
        "最深的在前：{journal}"
    );
    assert!(kept[1].contains(session(1).as_str()), "{journal}");
}

/// 过期清理和恢复撞上同一个：清理排在锁后面，等到了发现它已经不在，当没这回事，也不去动恢复好的那一份。
#[test]
fn a_sweep_waiting_for_the_lock_leaves_what_was_restored_meanwhile() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    let expired = "2026-09-01T12:00:00.000Z";
    let dir = binned(&root, 1, &first(None, "local"), expired);
    fs::create_dir_all(root.sessions_dir()).unwrap();
    let held = hold();
    let sweeping = std::thread::spawn({
        let root = root.clone();
        move || purge(&root, at(0), WEEK).unwrap()
    });
    // 清理列完目录、停在锁上；这时恢复走了。
    std::thread::sleep(Duration::from_millis(100));
    assert!(!sweeping.is_finished(), "清每一个都要先拿锁");
    fs::rename(&dir, root.session_dir(&session(1))).unwrap();
    drop(held);
    let purged = sweeping.join().unwrap();
    assert_eq!((purged.removed, purged.failed), (0, Vec::new()));
    assert!(
        root.session_dir(&session(1))
            .join("000000000001.jsonl")
            .exists()
    );
}

/// 反过来：恢复排在清理后面，等到了发现它清掉了，说没有，不留半个会话在原处。
#[test]
fn a_restore_waiting_for_the_lock_finds_it_gone() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    let dir = binned(&root, 1, &first(None, "local"), &at(0).to_string());
    let held = hold();
    let restoring = std::thread::spawn({
        let root = root.clone();
        move || restore(&root, &[session(1)], |_| ())
    });
    std::thread::sleep(Duration::from_millis(100));
    assert!(!restoring.is_finished());
    fs::remove_dir_all(&dir).unwrap();
    drop(held);
    assert!(matches!(
        restoring.join().unwrap(),
        Err(RestoreError::Missing)
    ));
    assert!(!root.session_dir(&session(1)).exists());
}
