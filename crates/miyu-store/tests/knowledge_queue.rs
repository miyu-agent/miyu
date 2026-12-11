//! 后台补的队列（施工 KB-1，接手 #90）：活计收尾那一刻排进来的不会没人补；同步那一路补完不再报在建；后台补不了的
//! 交回的问题里没有库名、没有路径（日志照它记）。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use miyu_store::knowledge::{IndexWatch, Knowledge, PendingList};
use miyu_store::root::DataRoot;

use crate::support::*;

fn kb(root: &DataRoot, id: &str) -> PathBuf {
    let dir = root.path().join("root/kb").join(id);
    std::fs::create_dir_all(&dir).expect("建得了");
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("写得进");
}

/// 把 `dir` 下 `name` 的改时刻往后推两秒（指纹变了，大小一样也算）。
fn touch_later(dir: &Path, name: &str) {
    let path = dir.join(name);
    let modified = std::fs::metadata(&path)
        .expect("在")
        .modified()
        .expect("有时刻");
    std::fs::File::options()
        .write(true)
        .open(&path)
        .expect("开得了")
        .set_modified(modified + std::time::Duration::from_secs(2))
        .expect("改得了");
}

/// 后台补 `bbb` 刚开头的那一刻（进度报第一声），改 `aaa`、列一回、排上、再起一趟活计（这一趟拿不到活计，当场退）：
/// 正在跑的那一趟这时已经补过 `aaa`，收尾前得再看一眼。
struct Meddler {
    knowledge: OnceLock<Weak<Knowledge>>,
    aaa: PathBuf,
    done: Mutex<bool>,
}

impl IndexWatch for Meddler {
    fn indexing(&self, kb: &str, done: usize, _total: usize) {
        if kb != "bbb" || done != 0 {
            return;
        }
        let mut meddled = self.done.lock().expect("拿得到锁");
        if *meddled {
            return;
        }
        *meddled = true;
        let knowledge = self.knowledge.get().and_then(Weak::upgrade).expect("还在");
        touch_later(&self.aaa, "a.md");
        let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
        assert_eq!(pending, ["aaa"], "补过的甲又要补");
        knowledge.schedule(&pending);
        let (_, problems) = knowledge.run_running();
        assert!(problems.is_empty(), "{problems:?}");
    }

    fn indexed(&self, _kb: &str) {}
}

#[test]
fn a_base_queued_as_the_worker_winds_down_still_gets_caught_up() {
    let scratch = Scratch::new("kb-queue-tail");
    let root = root_in(&scratch);
    let a = kb(&root, "aaa");
    let b = kb(&root, "bbb");
    write(&a, "a.md", "甲的第一篇。\n");
    write(&b, "b.md", "乙的第一篇。\n");
    let meddler = Arc::new(Meddler {
        knowledge: OnceLock::new(),
        aaa: a.clone(),
        done: Mutex::new(false),
    });
    let knowledge =
        Arc::new(Knowledge::new(&root).with_watch(Arc::clone(&meddler) as Arc<dyn IndexWatch>));
    meddler
        .knowledge
        .set(Arc::downgrade(&knowledge))
        .expect("头一回");

    let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
    assert_eq!(pending, ["aaa", "bbb"]);
    knowledge.schedule(&pending);
    let (_, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    assert!(*meddler.done.lock().expect("拿得到锁"), "插了一手");

    // 活计退了以后没有别的活计：甲要么补完了，要么还排着却没人补（一直「在建」到下次列库）。
    let PendingList(bases, _, pending) = knowledge.list_pending().expect("列得出");
    assert!(pending.is_empty(), "甲补完了：{pending:?}");
    assert!(
        bases.iter().all(|base| !base.indexing),
        "没有排着没人补的：{bases:?}"
    );
}

#[test]
fn a_sync_catch_up_of_a_queued_base_no_longer_says_indexing() {
    let scratch = Scratch::new("kb-queue-sync");
    let root = root_in(&scratch);
    let notes = kb(&root, "notes");
    write(&notes, "cat.md", "# 猫\n\n团子是一只橘猫\n");
    let knowledge = Knowledge::new(&root);
    let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
    knowledge.schedule(&pending);

    // 同步那一路（测评、会话里的收尾）先补完了：补完的不在建，后台那一份也不用再排着。
    let (bases, _) = knowledge.list().expect("补得了");
    assert_eq!(bases[0].documents, 1);
    assert!(!bases[0].indexing, "刚补完的不在建：{bases:?}");
    let PendingList(bases, _, _) = knowledge.list_pending().expect("列得出");
    assert!(!bases[0].indexing, "列库也不说在建：{bases:?}");
}

#[test]
fn a_failed_background_catch_up_names_no_base_and_no_path() {
    let scratch = Scratch::new("kb-queue-quiet");
    let root = root_in(&scratch);
    let away = scratch.0.join("private-folder-name");
    std::fs::create_dir_all(&away).expect("建得了");
    write(&away, "cat.md", "团子是一只橘猫\n");
    let written = away.display().to_string();
    let notes = kb(&root, "secret-base-name");
    std::fs::write(notes.join("kb.toml"), format!("mount = '{written}'\n")).expect("写得进");
    let knowledge = Knowledge::new(&root);
    let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
    assert_eq!(pending, ["secret-base-name"]);
    std::fs::rename(&away, scratch.0.join("gone")).expect("挪得走");
    knowledge.schedule(&pending);

    let (_, problems) = knowledge.run_running();
    assert_eq!(problems.len(), 1, "补不了的交回一项：{problems:?}");
    assert!(
        !problems[0].contains("secret-base-name") && !problems[0].contains("private-folder-name"),
        "日志照它记，库名、路径都不能有：{problems:?}"
    );
}

/// 收到「建好了」那一刻照头的做法重读一遍列库，记下读到的在建没有（施工 KB-2：macOS CI 上头读到过「建好了还在建」）。
struct Rereader {
    knowledge: OnceLock<Weak<Knowledge>>,
    seen: Mutex<Vec<bool>>,
}

impl IndexWatch for Rereader {
    fn indexing(&self, _kb: &str, _done: usize, _total: usize) {}

    fn indexed(&self, _kb: &str) {
        let knowledge = self.knowledge.get().and_then(Weak::upgrade).expect("还在");
        let PendingList(bases, _, _) = knowledge.list_pending().expect("列得出");
        self.seen
            .lock()
            .expect("拿得到锁")
            .push(bases.iter().any(|base| base.indexing));
    }
}

fn rereading(root: &DataRoot) -> (Arc<Knowledge>, Arc<Rereader>) {
    let rereader = Arc::new(Rereader {
        knowledge: OnceLock::new(),
        seen: Mutex::new(Vec::new()),
    });
    let knowledge =
        Arc::new(Knowledge::new(root).with_watch(Arc::clone(&rereader) as Arc<dyn IndexWatch>));
    rereader
        .knowledge
        .set(Arc::downgrade(&knowledge))
        .expect("头一回");
    (knowledge, rereader)
}

#[test]
fn a_base_said_indexed_no_longer_lists_as_indexing() {
    let scratch = Scratch::new("kb-queue-announce");
    let root = root_in(&scratch);
    let notes = kb(&root, "notes");
    write(&notes, "cat.md", "# 猫\n\n团子是一只橘猫\n");
    let (knowledge, rereader) = rereading(&root);

    // 后台那一路。
    let PendingList(_, _, pending) = knowledge.list_pending().expect("列得出");
    knowledge.schedule(&pending);
    let (_, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    // 不等补的搜、当场补完的那一路。
    write(&notes, "dog.md", "# 狗\n\n阿黄是一只土狗\n");
    knowledge
        .search_pending("阿黄", None, 5, None)
        .expect("搜得了");
    // 同步那一路。
    write(&notes, "fish.md", "# 鱼\n\n小红是一条金鱼\n");
    knowledge.list().expect("补得了");

    let seen = rereader.seen.lock().expect("拿得到锁").clone();
    assert_eq!(seen, [false, false, false], "报了建好了，重读不该还在建");
}
