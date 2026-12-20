//! 导入原始包（施工 SE-1 下）：导出再导入一个字节不差、带上标记；重导是空操作；存档的再导出、再导入还是存档；坏了的（哈希不对、
//! 序号不连、引用的 blob 不在包里、格式太新）什么都不留；同编号内容不一样的拒；回收处里同编号的旧条目比包新的拒（施工 TRI-1）。

use std::io::Write;

use zip::write::SimpleFileOptions;

use super::*;

/// 一个数据根里的会话目录和 blob 库。
struct Side {
    sessions: PathBuf,
    trashed: PathBuf,
    blobs: Blobs,
}

fn side(scratch: &Scratch, name: &str) -> Side {
    let root = scratch.path().join(name);
    fs::create_dir_all(&root).expect("建得了");
    Side {
        sessions: root.join("sessions"),
        trashed: root.join("trash").join("sessions"),
        blobs: Blobs::new(root.join("blobs")),
    }
}

fn marker(archive: bool) -> Marker {
    Marker {
        archive,
        miyu: String::new(),
        exported: String::new(),
    }
}

/// 在 `from` 里写一个会话（两段，引用一个 blob），打成包，交回包的位置、会话编号、两段的原文。
fn exported(scratch: &Scratch, from: &Side, n: u8) -> (PathBuf, SessionId, String, String) {
    let image = from.blobs.put(b"png bytes").expect("存得进");
    let id = session(n);
    let dir = from.sessions.join(id.as_str());
    fs::create_dir_all(&dir).expect("建得了");
    let first = format!("{}{}", line(1, "hi"), line(2, image.as_str()));
    let second = line(3, "bye");
    fs::write(dir.join("000000000001.jsonl"), &first).expect("写得进");
    fs::write(dir.join("000000000003.jsonl"), &second).expect("写得进");
    let out = scratch.path().join(format!("bundle-{n}.zip"));
    let parts = [Part {
        session: id.clone(),
        dir,
        upto: None,
    }];
    write(&parts, &from.blobs, &about(&id), &out).expect("打得成");
    (out, id, first, second)
}

fn sessions_in(side: &Side) -> Vec<String> {
    match fs::read_dir(&side.sessions) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => Vec::new(),
    }
}

#[test]
fn an_exported_bundle_imports_byte_for_byte_with_its_marker_and_again_is_a_no_op() {
    let scratch = Scratch::new();
    let (from, to) = (side(&scratch, "a"), side(&scratch, "b"));
    let (bundle, id, first, second) = exported(&scratch, &from, 1);
    let got = import(
        &bundle,
        &to.sessions,
        &to.trashed,
        &to.blobs,
        &marker(false),
    )
    .expect("导得进");
    assert_eq!(got.added, std::slice::from_ref(&id));
    let dir = to.sessions.join(id.as_str());
    assert_eq!(
        fs::read_to_string(dir.join("000000000001.jsonl")).expect("在"),
        first
    );
    assert_eq!(
        fs::read_to_string(dir.join("000000000003.jsonl")).expect("在"),
        second
    );
    let written: Marker =
        serde_json::from_slice(&fs::read(dir.join(MARKER)).expect("有标记")).expect("读得懂");
    assert_eq!(written.miyu, "0.0.0", "照清单填");
    assert!(!written.archive);
    assert!(
        to.blobs.get(&ContentHash::of(b"png bytes")).is_ok(),
        "blob 跟着进来"
    );
    let again = import(
        &bundle,
        &to.sessions,
        &to.trashed,
        &to.blobs,
        &marker(false),
    )
    .expect("重导不报错");
    assert!(again.added.is_empty());
    assert_eq!(again.present, [id]);
    assert_eq!(sessions_in(&to).len(), 1, "不留暂存目录");
}

#[test]
fn an_archive_stays_an_archive_when_exported_and_imported_again() {
    let scratch = Scratch::new();
    let (from, middle, last) = (
        side(&scratch, "a"),
        side(&scratch, "b"),
        side(&scratch, "c"),
    );
    let (bundle, id, _, _) = exported(&scratch, &from, 2);
    import(
        &bundle,
        &middle.sessions,
        &middle.trashed,
        &middle.blobs,
        &marker(true),
    )
    .expect("导得进");
    let again = scratch.path().join("again.zip");
    let parts = [Part {
        session: id.clone(),
        dir: middle.sessions.join(id.as_str()),
        upto: None,
    }];
    let written = write(&parts, &middle.blobs, &about(&id), &again).expect("打得成");
    assert!(written.manifest.sessions[0].archived);
    import(
        &again,
        &last.sessions,
        &last.trashed,
        &last.blobs,
        &marker(false),
    )
    .expect("导得进");
    let kept: Marker = serde_json::from_slice(
        &fs::read(last.sessions.join(id.as_str()).join(MARKER)).expect("有标记"),
    )
    .expect("读得懂");
    assert!(kept.archive, "人没要存档，包说是存档，照样是存档");
}

#[test]
fn a_different_session_with_the_same_id_is_refused() {
    let scratch = Scratch::new();
    let (from, to) = (side(&scratch, "a"), side(&scratch, "b"));
    let (bundle, id, _, _) = exported(&scratch, &from, 3);
    let dir = to.sessions.join(id.as_str());
    fs::create_dir_all(&dir).expect("建得了");
    fs::write(dir.join("000000000001.jsonl"), line(1, "something else")).expect("写得进");
    let got = import(
        &bundle,
        &to.sessions,
        &to.trashed,
        &to.blobs,
        &marker(false),
    );
    assert!(
        matches!(&got, Err(ImportError::Exists(same)) if *same == id),
        "{got:?}"
    );
    assert!(dir.join(MARKER).symlink_metadata().is_err());
}

/// 照 `entries` 自己拼一个包（清单原样写）。
fn crafted(scratch: &Scratch, name: &str, manifest: &Value, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = scratch.path().join(name);
    let mut zip = zip::ZipWriter::new(File::create(&path).expect("建得了"));
    let options = SimpleFileOptions::default();
    for (at, bytes) in entries {
        zip.start_file(*at, options).expect("写得进");
        zip.write_all(bytes).expect("写得进");
    }
    zip.start_file(MANIFEST, options).expect("写得进");
    zip.write_all(manifest.to_string().as_bytes())
        .expect("写得进");
    zip.finish().expect("收得了尾");
    path
}

fn one_segment_manifest(id: &SessionId, bytes: &[u8], format: u32) -> Value {
    serde_json::json!({
        "format": format, "miyu": "0.0.0", "exported": "2026-11-04T00:00:00Z", "main": id,
        "sessions": [{"id": id, "segments": [{
            "name": "000000000001.jsonl", "bytes": bytes.len(), "sha256": ContentHash::of(bytes)
        }]}],
        "blobs": [],
    })
}

#[test]
fn broken_bundles_leave_nothing_behind() {
    let scratch = Scratch::new();
    let to = side(&scratch, "b");
    let id = session(4);
    let at = format!("sessions/{id}/000000000001.jsonl");
    let good = format!("{}{}", line(1, "a"), line(2, "b"));
    let gap = format!("{}{}", line(1, "a"), line(3, "c"));
    let orphan = line(1, ContentHash::of(b"not shipped").as_str());
    let cases: Vec<(&str, Value, Vec<u8>, &str)> = vec![
        (
            "hash",
            one_segment_manifest(&id, b"other bytes\n", 1),
            good.clone().into_bytes(),
            "mismatch",
        ),
        (
            "gap",
            one_segment_manifest(&id, gap.as_bytes(), 1),
            gap.clone().into_bytes(),
            "mismatch",
        ),
        (
            "orphan",
            one_segment_manifest(&id, orphan.as_bytes(), 1),
            orphan.clone().into_bytes(),
            "mismatch",
        ),
        // 审计 #025（施工 AU-P1）：一段都没有的会话导进来只是一个空目录，开日志就是「没有」：整个拒。
        (
            "empty",
            serde_json::json!({
                "format": 1, "miyu": "0.0.0", "exported": "2026-11-04T00:00:00Z", "main": id,
                "sessions": [{"id": id, "segments": [], "upto": null}],
                "blobs": [],
            }),
            good.clone().into_bytes(),
            "mismatch",
        ),
        (
            "new",
            one_segment_manifest(&id, good.as_bytes(), FORMAT + 1),
            good.clone().into_bytes(),
            "too_new",
        ),
    ];
    for (name, manifest, bytes, expected) in cases {
        let bundle = crafted(
            &scratch,
            &format!("{name}.zip"),
            &manifest,
            &[(at.as_str(), &bytes)],
        );
        let got = import(
            &bundle,
            &to.sessions,
            &to.trashed,
            &to.blobs,
            &marker(false),
        );
        let kind = match &got {
            Err(ImportError::Mismatch(_)) => "mismatch",
            Err(ImportError::TooNew(_)) => "too_new",
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(kind, expected, "{name}");
        assert!(
            sessions_in(&to).is_empty(),
            "{name}: 什么都不留：{:?}",
            sessions_in(&to)
        );
    }
}

/// 在 `side` 的回收处里放会话 `id` 的旧条目：照 `segments`（段名、原文）写，带一个 `deleted_at`。
fn trashed(side: &Side, id: &SessionId, segments: &[(&str, &str)]) -> PathBuf {
    let dir = side.trashed.join(id.as_str());
    fs::create_dir_all(&dir).expect("建得了");
    for (name, text) in segments {
        fs::write(dir.join(name), text).expect("写得进");
    }
    fs::write(dir.join("deleted_at"), "2026-12-20T00:00:00.000Z\n").expect("写得进");
    dir
}

/// 回收处里的旧条目比包新（导出以后又说过话再删的，施工 TRI-1）：整个拒，会话目录里什么都不多，回收处一个字节不动。
#[test]
fn a_newer_trashed_copy_refuses_an_older_bundle_and_stays_untouched() {
    let scratch = Scratch::new();
    let (from, to) = (side(&scratch, "a"), side(&scratch, "b"));
    let (bundle, id, first, second) = exported(&scratch, &from, 5);
    let longer = format!("{second}{}", line(4, "导出以后又聊了一句"));
    let old = trashed(
        &to,
        &id,
        &[
            ("000000000001.jsonl", &first),
            ("000000000003.jsonl", &longer),
        ],
    );
    let got = import(
        &bundle,
        &to.sessions,
        &to.trashed,
        &to.blobs,
        &marker(false),
    );
    assert!(
        matches!(&got, Err(ImportError::Exists(same)) if *same == id),
        "{got:?}"
    );
    assert!(sessions_in(&to).is_empty(), "{:?}", sessions_in(&to));
    assert_eq!(
        fs::read_to_string(old.join("000000000003.jsonl")).expect("还在"),
        longer
    );
    assert_eq!(
        fs::read_to_string(old.join("000000000001.jsonl")).expect("还在"),
        first
    );
}

/// 回收处里的旧条目和包一样、或者是包的开头：照常导进来（收掉旧条目是端点落盘以后的事，这里不动回收处）。
#[test]
fn a_trashed_copy_that_is_the_start_of_the_bundle_lets_it_in() {
    let scratch = Scratch::new();
    let from = side(&scratch, "a");
    let (bundle, id, first, second) = exported(&scratch, &from, 6);
    let half = line(1, "hi");
    let cases: [(&str, Vec<(&str, &str)>); 3] = [
        (
            "same",
            vec![
                ("000000000001.jsonl", &first),
                ("000000000003.jsonl", &second),
            ],
        ),
        ("one", vec![("000000000001.jsonl", &first)]),
        ("half", vec![("000000000001.jsonl", &half)]),
    ];
    for (name, segments) in cases {
        let to = side(&scratch, name);
        let old = trashed(&to, &id, &segments);
        let got = import(
            &bundle,
            &to.sessions,
            &to.trashed,
            &to.blobs,
            &marker(false),
        )
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        assert_eq!(got.added, std::slice::from_ref(&id), "{name}");
        assert!(old.join("deleted_at").exists(), "{name}: 回收处这里不动");
    }
}
