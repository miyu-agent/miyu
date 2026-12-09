//! 断电以后日志的末尾（施工 LW-41，`store.md` 第 5 条第 4 款）：平常追加不强制写盘（施工 IO-1），断电、死机时系统还没写回的
//! 最后一截可能缺了、只写了一半，或者文件的长度落了盘、内容没落（读出来是一串零字节）。打开时照「截掉最后半行」收：前面的
//! 整行原样都在，截到最后一个完整行的末尾，接着写的接在它后面。

use super::*;

/// 关上的日志里写着第 1 到第 `to` 号，交回第一段的路径和这几行的原文。
fn written(dir: &Path, to: u64) -> (PathBuf, String) {
    let mut log = SessionLog::create(dir, SEGMENT_LIMIT).unwrap();
    log.append(&said_range(1, to)).unwrap();
    drop(log);
    let whole = said_range(1, to).iter().map(line_of).collect();
    (dir.join("000000000001.jsonl"), whole)
}

/// 打开时只剩 `kept` 那几行、文件截回它们的原文，接着写第 `kept + 1` 号，再打开一条不缺。
fn reopens_with(dir: &Path, path: &Path, kept: u64, whole: &str) {
    let (mut log, events) = SessionLog::open(dir, SEGMENT_LIMIT).unwrap();
    assert_eq!(events, said_range(1, kept));
    assert_eq!(fs::read_to_string(path).unwrap(), whole, "截到最后一个整行");
    log.append(&said_range(kept + 1, kept + 1)).unwrap();
    drop(log);
    let (_, events) = SessionLog::open(dir, SEGMENT_LIMIT).unwrap();
    assert_eq!(events, said_range(1, kept + 1), "接在整行后面");
}

#[test]
fn a_tail_cut_inside_a_character_is_cut_off() {
    let scratch = Scratch::new();
    let dir = dir(&scratch);
    let (path, _) = written(&dir, 3);
    // 第 3 行停在「第」字的第二个字节上：不是 UTF-8 的半行也照半行截。
    let two = said_range(1, 2).iter().map(line_of).collect::<String>();
    let third = line_of(&said(3));
    let inside = third.find('第').unwrap() + 2;
    fs::write(
        &path,
        [two.as_bytes(), &third.as_bytes()[..inside]].concat(),
    )
    .unwrap();
    reopens_with(&dir, &path, 2, &two);
}

#[test]
fn a_last_line_that_never_reached_the_disk_is_simply_missing() {
    let scratch = Scratch::new();
    let dir = dir(&scratch);
    let (path, _) = written(&dir, 3);
    let two = said_range(1, 2).iter().map(line_of).collect::<String>();
    fs::write(&path, &two).unwrap();
    reopens_with(&dir, &path, 2, &two);
}

#[test]
fn a_tail_of_zero_bytes_is_cut_off() {
    // 长度落了盘、最后两行的内容没落：读出来是一样长的一串零字节，中间没有换行。
    let scratch = Scratch::new();
    let dir = dir(&scratch);
    let (path, whole) = written(&dir, 4);
    let two = said_range(1, 2).iter().map(line_of).collect::<String>();
    let zeros = vec![0_u8; whole.len() - two.len()];
    fs::write(&path, [two.as_bytes(), &zeros].concat()).unwrap();
    reopens_with(&dir, &path, 2, &two);
}

#[test]
fn a_new_segment_of_zero_bytes_after_a_full_one_is_emptied() {
    // 换段时前一段强制写过盘；新的一段名字和长度落了盘、内容没落。
    let scratch = Scratch::new();
    let dir = dir(&scratch);
    let mut log = SessionLog::create(&dir, 1).unwrap();
    log.append(&said_range(1, 2)).unwrap();
    log.append(&said_range(3, 4)).unwrap();
    drop(log);
    let last = dir.join("000000000003.jsonl");
    let length = fs::metadata(&last).unwrap().len();
    fs::write(&last, vec![0_u8; usize::try_from(length).unwrap()]).unwrap();
    let (mut log, events) = SessionLog::open(&dir, 1).unwrap();
    assert_eq!(events, said_range(1, 2));
    assert_eq!(fs::read(&last).unwrap(), b"", "新的一段截成空的");
    log.append(&said_range(3, 3)).unwrap();
    drop(log);
    let (_, events) = SessionLog::open(&dir, 1).unwrap();
    assert_eq!(events, said_range(1, 3));
}

#[test]
fn zero_bytes_followed_by_a_whole_line_are_reported_not_fixed() {
    // 中间一截内容没落、后面的落了：零字节和后面那一行连成一行，读不懂。照「中间坏了一行」报，不截、不改（打开的一方只读
    // 地看坏行以前的，施工 YC-6）。ext4 的 `data=ordered`、btrfs 上不会这样，留着这一条看报的是哪一行。
    let scratch = Scratch::new();
    let dir = dir(&scratch);
    let (path, _) = written(&dir, 3);
    let one = line_of(&said(1));
    let zeros = vec![0_u8; line_of(&said(2)).len() - 1];
    let bytes = [one.as_bytes(), &zeros, line_of(&said(3)).as_bytes()].concat();
    fs::write(&path, &bytes).unwrap();
    assert_broken(&dir, "000000000001.jsonl", 2, "not readable");
    assert_eq!(fs::read(&path).unwrap(), bytes, "不自动修");
}
