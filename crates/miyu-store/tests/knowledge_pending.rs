//! 列库不等补（列表卡几秒的那一处）：`list_pending` 只扫、不重建——要补的带 `indexing`、搁在一边；
//! 后台补（`run_running`）补完下一回就对；排队标志在出错的那一趟也清（坏库不在建带到重启）；
//! 同一个库在补的正文着改也不转圈（活计每个库只补一趟）；已经排着的再排还是一项（施工 KB-1：队列是集合，原来的「代」从不涨）。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use miyu_store::knowledge::{IndexWatch, Knowledge, PendingList, PendingListing, Reason};
use miyu_store::root::DataRoot;

use crate::support::*;

fn kb(root: &DataRoot, id: &str) -> PathBuf {
    let dir = root.path().join("root/kb").join(id);
    std::fs::create_dir_all(&dir).expect("建得了");
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().expect("有上一级")).expect("建得了");
    std::fs::write(path, text).expect("写得进");
}

/// 把 `dir` 下 `name` 的改时刻往前推一秒（指纹变了、`size` 照旧也算）。
fn touch_later(dir: &Path, name: &str) {
    let path = dir.join(name);
    let modified = std::fs::metadata(&path)
        .expect("在")
        .modified()
        .expect("有时刻");
    let later = modified + std::time::Duration::from_secs(2);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .expect("开得了")
        .set_modified(later)
        .expect("改得了");
}

#[test]
fn list_pending_answers_from_the_index_and_background_catches_up() {
    let scratch = Scratch::new("kb-pending");
    let root = root_in(&scratch);
    let notes = kb(&root, "notes");
    write(&notes, "cat.md", "# 猫\n\n团子是一只橘猫\n");
    let knowledge = Knowledge::new(&root);
    // 头一回：要补，列出来还没数（补之前的 0），带 `indexing`；跳过的没有。
    let PendingList(bases, skipped, pending) = knowledge.list_pending().expect("列得出");
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(pending, ["notes"]);
    assert_eq!(bases[0].id, "notes");
    assert!(bases[0].indexing, "要补的带在建");
    assert_eq!((bases[0].documents, bases[0].chunks), (0, 0), "补之前的数");

    // 后台补完，下一回同步那一路就对，`indexing` 没了。
    knowledge.schedule(&pending);
    let (skipped, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    assert!(skipped.is_empty(), "{skipped:?}");
    let (bases, _) = knowledge.list().expect("列得出");
    assert_eq!((bases[0].documents, bases[0].chunks), (1, 1));
    assert!(!bases[0].indexing, "补完了没在建");
}

#[test]
fn a_stale_base_still_says_indexing_while_it_is_only_queued() {
    let scratch = Scratch::new("kb-pending-queued");
    let root = root_in(&scratch);
    let notes = kb(&root, "notes");
    write(&notes, "cat.md", "# 猫\n\n团子是一只橘猫\n");
    let knowledge = Knowledge::new(&root);
    knowledge.list().expect("补得了");

    // 文件改了：下一回列库带在建、数还是旧的；排上后台、还没真补的那一刻也带在建。
    write(
        &notes,
        "cat.md",
        "# 猫\n\n团子现在是一只胖猫了，尾巴很长很长\n",
    );
    let PendingList(bases, _, pending) = knowledge.list_pending().expect("列得出");
    assert_eq!(pending, ["notes"]);
    assert!(bases[0].indexing);
    assert_eq!(bases[0].documents, 1, "数还是旧的（补之前）");
    knowledge.schedule(&pending);
    let PendingList(bases, _, _) = knowledge.list_pending().expect("列得出");
    assert!(
        bases[0].indexing,
        "排队等后台的也算在建（不然头会以为建完了）"
    );

    let (_, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    let (bases, _) = knowledge.list().expect("列得出");
    assert!(!bases[0].indexing);
}

#[test]
fn a_queued_base_rescheduled_while_running_is_not_swallowed() {
    let scratch = Scratch::new("kb-pending-resched");
    let root = root_in(&scratch);
    let notes = kb(&root, "notes");
    write(&notes, "a.md", "第一篇内容\n");
    let knowledge = Arc::new(Knowledge::new(&root));
    knowledge.list().expect("补得了");

    // 排上后台，另一头直接 `catch_up_one` 补掉它（拿同一把补的锁）。
    knowledge.schedule(&["notes".to_string()]);
    let skipped = knowledge.catch_up_one("notes").expect("补得了");
    assert!(skipped.is_empty());
    // `catch_up_one` 补完拿出队列：`indexing` 没了。
    let (bases, _) = knowledge.list().expect("列得出");
    assert!(!bases[0].indexing);

    // 文件又变、又列了一回、又排上：还在队列里（下一趟活计领它），补完才拿掉。
    write(&notes, "a.md", "第一篇改了，内容长了不少。\n");
    let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
    knowledge.schedule(&pending);
    let PendingList(bases, _, _) = knowledge.list_pending().expect("列得出");
    assert!(bases[0].indexing, "排着的算在建");
    let (_, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    let (bases, _) = knowledge.list().expect("列得出");
    assert!(!bases[0].indexing);
}

#[test]
fn a_broken_base_does_not_stay_indexing_forever() {
    // 挂的目录挪走了：补不了。排上后台补过一趟（报错交回），标志清了——`indexing` 只剩真在补的锁。
    // 不清的话一个坏库会「在建」到重启（页面重建按钮一直灰着）。
    let scratch = Scratch::new("kb-pending-broken");
    let root = root_in(&scratch);
    let away = scratch.0.join("away-notes");
    std::fs::create_dir_all(&away).expect("建得了");
    std::fs::write(away.join("cat.md"), "团子是一只橘猫\n").expect("写得进");
    let written = away.display().to_string();
    let notes = kb(&root, "notes");
    std::fs::write(notes.join("kb.toml"), format!("mount = '{written}'\n")).expect("写得进");
    let knowledge = Knowledge::new(&root);
    knowledge.list().expect("补得了");

    write(
        &away,
        "cat.md",
        "# 猫\n\n团子现在是一只胖猫了，尾巴很长很长\n",
    );
    touch_later(&away, "cat.md");
    let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
    assert_eq!(pending, ["notes"]);
    // 挪走目录：这一趟补不了（`Unavailable`），交回错；标志照样清。
    std::fs::rename(&away, scratch.0.join("gone")).expect("挪得走");
    knowledge.schedule(&pending);
    let error = knowledge.catch_up_one("notes").expect_err("补不了");
    assert!(
        matches!(error, miyu_store::knowledge::KnowledgeError::Unavailable(_)),
        "{error:?}"
    );
    let (bases, _) = knowledge.list().expect("列得出");
    assert!(!bases[0].indexing, "出错那一趟也拿出了队列：{bases:?}");
}

#[test]
fn a_base_that_keeps_changing_does_not_block_the_queue() {
    // `run_running` 一趟里一个库只补一次：正文着改的库补一趟（补完以后又排上的等这一轮别的库补过再补），
    // 后面排着的库照样补到——不会对着一个库转圈。
    let scratch = Scratch::new("kb-pending-spin");
    let root = root_in(&scratch);
    let a = kb(&root, "aaa");
    let b = kb(&root, "bbb");
    write(&a, "a.md", "甲的第一篇内容，写得长一些。\n");
    write(&b, "b.md", "乙的第一篇内容，写得长一些。\n");
    let knowledge = Arc::new(Knowledge::new(&root));
    knowledge.list().expect("补得了");

    write(&a, "a.md", "甲的第二篇，内容又长了不少。\n");
    write(&b, "b.md", "乙也改了，内容同样长了起来。\n");
    let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
    assert_eq!(pending, ["aaa", "bbb"]);
    knowledge.schedule(&pending);

    // 甲补的那一刻又改一次、又列一回、又排上（不在本趟转圈）。
    let knowledge2 = Arc::clone(&knowledge);
    let a_dir = a.clone();
    let changer = std::thread::spawn(move || {
        touch_later(&a_dir, "a.md");
        let PendingList(_, _, again) = knowledge2.list_pending().expect("列得出");
        knowledge2.schedule(&again);
    });
    let (_, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    changer.join().expect("完事了");
    let (bases, _) = knowledge.list().expect("列得出");
    assert_eq!(bases.len(), 2);
    assert!(
        bases.iter().all(|base| base.documents == 1),
        "甲乙都补到了（排后面的没被堵住）：{bases:?}"
    );
}

#[test]
fn listing_pending_shows_the_new_file_at_once_and_reports_skips() {
    // `kb.documents` 那一路：刚加的文件立刻在列（块数补完才对），读不了的照旧报 `skipped`。
    let scratch = Scratch::new("kb-pending-docs");
    let root = root_in(&scratch);
    let notes = kb(&root, "notes");
    write(&notes, "ok.md", "能进的一篇\n");
    let knowledge = Knowledge::new(&root);
    knowledge.listing("notes").expect("列得出");
    write(&notes, "new.md", "# 新\n\n刚加的\n");
    std::fs::write(notes.join("latin1.txt"), [b'c', b'a', 0xe9, b'\n']).expect("写得进");
    let PendingListing(listing, skipped, pending) =
        knowledge.listing_pending("notes").expect("列得出");
    let paths: Vec<&str> = listing.documents.iter().map(|d| d.path.as_str()).collect();
    assert_eq!(
        paths,
        ["latin1.txt", "new.md", "ok.md"],
        "照路径排，刚加的立刻在列"
    );
    assert!(
        skipped.is_empty(),
        "这一回还没补，跳过的还没记（下一回才准）: {skipped:?}"
    );
    assert_eq!(pending, ["notes"], "要补的这个库交回去了");
    let PendingListing(synced, _, _) = knowledge.listing_pending("notes").expect("列得出");
    assert_eq!(synced.documents.len(), 3);
    // 补完以后：跳过的还是会被报回来（`skip_stamp` 的原因），块数也对了。
    knowledge.schedule(&pending);
    let (_, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    let (_, skipped) = knowledge.listing("notes").expect("列得出");
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert_eq!(skipped[0].reason, Reason::NotUtf8);
}

/// 记下「建好了」推了几次（同 `knowledge_progress` 的 `Recorder`，这里只数 `indexed`）。
#[derive(Default)]
struct Counter {
    indexed: Mutex<usize>,
}

impl IndexWatch for Counter {
    fn indexing(&self, _kb: &str, _done: usize, _total: usize) {}

    fn indexed(&self, _kb: &str) {
        *self.indexed.lock().expect("拿得到锁") += 1;
    }
}

#[test]
fn tight_list_pending_loop_rebuilds_a_stale_base_exactly_once() {
    // 反馈环回归：紧循环 `list_pending`（同头每收到一个 `kb.indexed` 就重读 `kb.list`）排队中的
    // id 不再被反复排时，同一个库只真重建一趟（`indexed` 只推一声），不会随列库次数涨。
    let scratch = Scratch::new("kb-pending-loop");
    let root = root_in(&scratch);
    let notes = kb(&root, "notes");
    write(
        &notes,
        "cat.md",
        "# 猫\n\n团子是一只橘猫，每天在窗台上晒太阳。\n",
    );
    let counter = Arc::new(Counter::default());
    let knowledge = Knowledge::new(&root).with_watch(Arc::clone(&counter) as Arc<dyn IndexWatch>);
    knowledge.list().expect("补得了");
    let before = *counter.indexed.lock().expect("拿得到锁");

    // 文件改了、指纹过期：紧循环列库+排队+补，直到列库不再报要补的。
    write(
        &notes,
        "cat.md",
        "# 猫\n\n团子现在是一只胖猫了，尾巴很长很长。\n",
    );
    let mut lists = 0;
    loop {
        lists += 1;
        let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
        if pending.is_empty() {
            break;
        }
        assert!(lists < 100, "列了 {lists} 回还没停（在转圈）");
        knowledge.schedule(&pending);
        let (_, problems) = knowledge.run_running();
        assert!(problems.is_empty(), "{problems:?}");
    }
    assert!(lists > 1, "紧循环至少列了几回：{lists}");
    let after = *counter.indexed.lock().expect("拿得到锁");
    assert_eq!(after - before, 1, "真重建只一趟（列库 {lists} 回）");
    let (bases, _) = knowledge.list().expect("列得出");
    assert!(!bases[0].indexing, "停了不算在建：{bases:?}");
}
