//! 删了的会话导回来（施工 TRI-1）：删失败时收回刚写的 `deleted_at`；回收处里同编号的旧条目是活动会话日志开头的，附件挪回、
//! 旧条目删掉，删了能再删；不是开头的、附件同名内容不一样的不动；没有的什么都不做。

use super::*;

/// 一行中文的事件：序号 `seq`。
fn line(seq: u64, text: &str) -> String {
    format!("{{\"seq\":{seq},\"type\":\"note\",\"body\":{{\"text\":\"{text}\"}}}}\n")
}

/// 在原处造会话 `session`：一段日志，照 `text` 写。
fn live(root: &DataRoot, session: &SessionId, text: &str) -> std::path::PathBuf {
    let dir = root.session_dir(session);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("000000000001.jsonl"), text).unwrap();
    dir
}

/// 回收处里放会话 `session` 的旧条目：一段日志照 `text` 写，附件照 `attachments`（名字、内容）。
fn old(
    root: &DataRoot,
    session: &SessionId,
    text: &str,
    attachments: &[(&str, &[u8])],
) -> std::path::PathBuf {
    let dir = trashed(root, session, "2026-09-30T12:00:00.000Z\n");
    fs::write(dir.join("000000000001.jsonl"), text).unwrap();
    if !attachments.is_empty() {
        fs::create_dir_all(dir.join("attachments")).unwrap();
    }
    for (name, bytes) in attachments {
        fs::write(dir.join("attachments").join(name), bytes).unwrap();
    }
    dir
}

#[test]
fn a_discard_that_cannot_move_takes_its_stamp_back() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    let (clash, blocked) = (session(1), session(2));
    // 回收处里已经有同名的（两处并存的老毛病留下的）：改名撞上。
    let from = live(&root, &clash, &line(1, "还在原处"));
    trashed(&root, &clash, "2026-09-29T12:00:00.000Z\n");
    let error = discard(&root, &clash, at(0)).unwrap_err();
    assert_ne!(error.kind(), io::ErrorKind::NotFound, "{error}");
    assert!(!from.join(DELETED_AT).exists(), "改名没成，收回 deleted_at");
    assert_eq!(
        fs::read_to_string(from.join("000000000001.jsonl")).unwrap(),
        line(1, "还在原处")
    );
    assert_eq!(
        fs::read_to_string(
            root.trashed_sessions()
                .join(clash.as_str())
                .join(DELETED_AT)
        )
        .unwrap(),
        "2026-09-29T12:00:00.000Z\n",
        "回收处里那一个不动"
    );
    // 回收处建不了：`trash/sessions` 被一个文件占着。
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    let from = live(&root, &blocked, &line(1, "建不了回收处"));
    fs::create_dir_all(root.path().join("root/trash")).unwrap();
    fs::write(root.trashed_sessions(), b"not a dir").unwrap();
    discard(&root, &blocked, at(0)).unwrap_err();
    assert!(
        !from.join(DELETED_AT).exists(),
        "建不了回收处，收回 deleted_at"
    );
    assert!(from.join("000000000001.jsonl").exists());
}

#[test]
fn a_trashed_head_is_cleared_with_its_attachments_moved_back_and_deletes_again() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    let id = session(3);
    let head = line(1, "导出时的一句");
    let whole = format!("{head}{}", line(2, "导回来以后"));
    let dir = live(&root, &id, &whole);
    fs::create_dir_all(dir.join("attachments")).unwrap();
    fs::write(dir.join("attachments").join("同一张.png"), b"same").unwrap();
    let trash = old(
        &root,
        &id,
        &head,
        &[
            ("截图一.png", "图一的字节".as_bytes()),
            ("同一张.png", b"same"),
        ],
    );
    assert_eq!(forget_superseded(&root, &id).unwrap(), Superseded::Cleared);
    assert!(!trash.exists(), "旧条目删了");
    assert_eq!(
        fs::read(dir.join("attachments").join("截图一.png")).unwrap(),
        "图一的字节".as_bytes(),
        "附件挪回活动会话"
    );
    assert_eq!(
        fs::read(dir.join("attachments").join("同一张.png")).unwrap(),
        b"same"
    );
    assert_eq!(
        fs::read_to_string(dir.join("000000000001.jsonl")).unwrap(),
        whole
    );
    discard(&root, &id, at(1)).unwrap();
    assert!(!dir.exists(), "再删挪得进回收处");
    assert_eq!(
        forget_superseded(&root, &session(4)).unwrap(),
        Superseded::Absent
    );
}

#[test]
fn a_trashed_copy_that_is_not_a_head_stays() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    let (newer, other) = (session(5), session(6));
    // 回收处里的比活动的多一句：不是开头，不动。
    let shared = line(1, "都有的一句");
    live(&root, &newer, &shared);
    let trash = old(
        &root,
        &newer,
        &format!("{shared}{}", line(2, "只有回收处里有")),
        &[],
    );
    assert_eq!(forget_superseded(&root, &newer).unwrap(), Superseded::Kept);
    assert!(trash.join("000000000001.jsonl").exists());
    // 活动会话不在的也不动。
    let lonely = old(&root, &other, &shared, &[]);
    assert_eq!(forget_superseded(&root, &other).unwrap(), Superseded::Kept);
    assert!(lonely.exists());
}

#[test]
fn an_attachment_with_other_bytes_keeps_the_trashed_copy() {
    let scratch = Scratch::new();
    let root = root_in(&scratch);
    let id = session(7);
    let head = line(1, "附件撞名");
    let dir = live(&root, &id, &head);
    fs::create_dir_all(dir.join("attachments")).unwrap();
    fs::write(dir.join("attachments").join("撞名.txt"), "活动会话的").unwrap();
    let trash = old(&root, &id, &head, &[("撞名.txt", "回收处的".as_bytes())]);
    let error = forget_superseded(&root, &id).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "{error}");
    assert_eq!(
        fs::read_to_string(trash.join("attachments").join("撞名.txt")).unwrap(),
        "回收处的",
        "挪不动的不删旧条目"
    );
    assert_eq!(
        fs::read_to_string(dir.join("attachments").join("撞名.txt")).unwrap(),
        "活动会话的",
        "不覆盖"
    );
}
