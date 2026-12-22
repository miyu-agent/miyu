//! 只读存档转成能接着聊的（施工 ARC-1）：标记改了、别的格照旧，日志一个字节不动，记下末尾的序号（跨段、空的末段、写了一半的
//! 末行都数得对）；不是存档的、转过的什么都不写；写不成的还是存档；以前写的标记照样读得进；转了的再导出、再导入都不是存档。

use super::*;

/// 会话目录里写几段、写一份标记 `marker`，交回目录。
fn archive(scratch: &Scratch, name: &str, segments: &[(&str, &str)], marker: &str) -> PathBuf {
    let dir = scratch.path().join(name);
    fs::create_dir_all(&dir).expect("建得了");
    for (segment, text) in segments {
        fs::write(dir.join(segment), text).expect("写得进");
    }
    fs::write(dir.join(MARKER), marker).expect("写得进");
    dir
}

/// 以前的核心写的标记：没有 `continued_after` 那一格。
const OLD: &str = r#"{"archive":true,"miyu":"0.7.4","exported":"2026-11-08T00:00:00Z"}"#;

fn seq(n: u64) -> Option<Seq> {
    Seq::new(n)
}

/// 一份日志：名字，各段的段名和内容，末尾那一条的序号。
type Case = (&'static str, Vec<(&'static str, String)>, u64);

#[test]
fn an_archive_becomes_a_live_session_and_remembers_where_its_log_ended() {
    let scratch = Scratch::new();
    let two = format!("{}{}", line(1, "hi"), line(2, "yo"));
    let cases: [Case; 4] = [
        ("one", vec![("000000000001.jsonl", two.clone())], 2),
        (
            "two",
            vec![
                ("000000000001.jsonl", two.clone()),
                ("000000000003.jsonl", line(3, "bye")),
            ],
            3,
        ),
        // 刚换段、还没写的空段；分叉出来的第一段不从 1 数起。
        (
            "empty",
            vec![
                ("000000000007.jsonl", line(7, "fork")),
                ("000000000008.jsonl", String::new()),
            ],
            7,
        ),
        // 末尾没写完的半行：载入时截掉，不算。
        (
            "half",
            vec![("000000000001.jsonl", format!("{two}{{\"seq\":3,"))],
            2,
        ),
    ];
    for (name, segments, last) in cases {
        let segments: Vec<(&str, &str)> = segments
            .iter()
            .map(|(segment, text)| (*segment, text.as_str()))
            .collect();
        let dir = archive(&scratch, name, &segments, OLD);
        assert!(archived(&dir), "以前的标记读得进");
        assert!(unarchive(&dir).expect("转得成"), "{name}");
        assert!(!archived(&dir));
        assert_eq!(
            marked(&dir),
            Some(Marker {
                archive: false,
                miyu: "0.7.4".to_string(),
                exported: "2026-11-08T00:00:00Z".to_string(),
                continued_after: seq(last),
            }),
            "{name}"
        );
        for (segment, text) in &segments {
            assert_eq!(
                fs::read_to_string(dir.join(segment)).expect("读得出"),
                *text,
                "日志一个字节不动"
            );
        }
        // 再转一次什么都不写，后面又聊了几句也不往后挪。
        let kept = fs::read(dir.join(MARKER)).expect("读得出");
        let tail = dir.join(segments.last().expect("有一段").0);
        fs::write(&tail, format!("{}{}", segments[0].1, line(9, "more"))).expect("写得进");
        assert!(!unarchive(&dir).expect("空操作"), "{name}");
        assert_eq!(fs::read(dir.join(MARKER)).expect("读得出"), kept);
        assert_eq!(leftovers(&dir), Vec::<String>::new(), "没留下临时文件");
    }
}

#[test]
fn what_is_not_an_archive_is_left_alone() {
    let scratch = Scratch::new();
    let segments = [("000000000001.jsonl", "")];
    let live = r#"{"archive":false,"miyu":"","exported":""}"#;
    for (name, marker) in [("live", live), ("broken", "not json")] {
        let dir = archive(&scratch, name, &segments, marker);
        assert!(!unarchive(&dir).expect("空操作"));
        assert_eq!(
            fs::read_to_string(dir.join(MARKER)).expect("读得出"),
            marker
        );
    }
    let plain = scratch.path().join("plain");
    fs::create_dir_all(&plain).expect("建得了");
    assert!(!unarchive(&plain).expect("空操作"));
    assert!(!plain.join(MARKER).exists());
}

#[test]
fn a_conversion_that_cannot_finish_leaves_the_archive_as_it_was() {
    let scratch = Scratch::new();
    // 一条都没有的日志：不知道从哪一条以后算，不转。
    for (name, segments) in [
        ("none", Vec::new()),
        ("blank", vec![("000000000001.jsonl", "")]),
    ] {
        let dir = archive(&scratch, name, &segments, OLD);
        assert!(unarchive(&dir).is_err(), "{name}");
        assert!(archived(&dir));
        assert_eq!(fs::read_to_string(dir.join(MARKER)).expect("读得出"), OLD);
    }
}

#[test]
fn a_converted_session_is_exported_and_imported_as_a_live_one() {
    let scratch = Scratch::new();
    let id = session(1);
    let dir = archive(
        &scratch,
        id.as_str(),
        &[("000000000001.jsonl", &line(1, "hi"))],
        OLD,
    );
    let parts = [Part {
        session: id.clone(),
        dir: dir.clone(),
        upto: None,
    }];
    let blobs = Blobs::new(scratch.path().join("blobs"));
    let pack = |name: &str| {
        let out = scratch.path().join(name);
        let written = write(&parts, &blobs, &about(&id), &out).expect("打得成");
        (out, written.manifest.sessions[0].archived)
    };
    assert!(pack("before.zip").1);
    assert!(unarchive(&dir).expect("转得成"));
    let (bundle, still) = pack("after.zip");
    assert!(!still);
    let elsewhere = scratch.path().join("elsewhere");
    import(
        &bundle,
        &elsewhere.join("sessions"),
        &elsewhere.join("trash"),
        &Blobs::new(elsewhere.join("blobs")),
        &Marker::default(),
    )
    .expect("导得进");
    assert!(!archived(&elsewhere.join("sessions").join(id.as_str())));
}
