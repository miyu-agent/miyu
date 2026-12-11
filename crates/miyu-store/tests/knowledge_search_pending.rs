//! 搜不等补（施工 KB-1，`internal/blueprint/knowledge.md`「怎么走」第三条第 8 款）：要补的少当场补完再搜；多的照现有的
//! 索引搜、交回要排后台的库、带 `partial`；排着的、正在补的不碰，也带 `partial`；后台补完再搜就全了。

use std::path::{Path, PathBuf};

use miyu_store::knowledge::{Knowledge, PendingSearch};
use miyu_store::root::DataRoot;

use crate::support::*;

fn kb(root: &DataRoot, id: &str) -> PathBuf {
    let dir = root.path().join("root/kb").join(id);
    std::fs::create_dir_all(&dir).expect("建得了");
    dir
}

fn notes(dir: &Path, count: usize) {
    for n in 0..count {
        std::fs::write(
            dir.join(format!("d{n}.md")),
            format!("# 笔记 {n}\n\n团子是一只橘猫。\n"),
        )
        .expect("写得进");
    }
}

fn search(knowledge: &Knowledge) -> PendingSearch {
    knowledge
        .search_pending("团子", None, 5, None)
        .expect("搜得了")
}

#[test]
fn a_few_new_documents_are_caught_up_on_the_spot() {
    let scratch = Scratch::new("kb-search-few");
    let root = root_in(&scratch);
    notes(&kb(&root, "notes"), 3);
    let knowledge = Knowledge::new(&root);
    let found = search(&knowledge);
    assert!(!found.partial, "几篇的当场补完");
    assert!(found.pending.is_empty());
    assert_eq!(found.hits.len(), 3);
}

#[test]
fn many_new_documents_are_searched_as_indexed_and_queued() {
    let scratch = Scratch::new("kb-search-many");
    let root = root_in(&scratch);
    let dir = kb(&root, "notes");
    notes(&dir, 2);
    let knowledge = Knowledge::new(&root);
    knowledge.list().expect("补得了");
    notes(&dir, 40);

    let found = search(&knowledge);
    assert!(found.partial, "要补的多的不等");
    assert_eq!(found.pending, ["notes"]);
    assert_eq!(found.hits.len(), 2, "照补之前的索引搜到旧的两篇");

    // 排着的不再交回去排，照样带 `partial`；后台补完再搜就全了。
    knowledge.schedule(&found.pending);
    let queued = search(&knowledge);
    assert!(queued.partial && queued.pending.is_empty(), "{queued:?}");
    let (_, problems) = knowledge.run_running();
    assert!(problems.is_empty(), "{problems:?}");
    let done = search(&knowledge);
    assert!(!done.partial, "{done:?}");
    assert_eq!(done.hits.len(), 5);
}
