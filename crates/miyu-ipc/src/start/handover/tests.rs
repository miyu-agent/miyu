use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use super::*;
use crate::lock::Lock;
use crate::test_support::{Scratch, script};

/// 测试里的钟：慢了不叫谁，最多等 30 秒。
fn clock() -> Clock<'static> {
    let patience = Patience {
        slow: Duration::from_secs(30),
        limit: Duration::from_secs(30),
    };
    Clock::new(patience, crate::start::QUIET)
}

/// 拉起锁现在在不在别人手里：另开一次试拿，拿到当场放。
fn spawn_lock_held(root: &DataRoot) -> bool {
    let file = spawn_lock_file(root).expect("打得开");
    match file.try_lock() {
        Ok(()) => file.unlock().map(|()| false).expect("放得掉"),
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(error)) => panic!("{error}"),
    }
}

/// 不用换的（核心已经不在、已经不旧）：什么都不做，不拉起，拉起锁放回去。
#[tokio::test]
async fn nothing_is_done_when_the_core_need_not_go() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let never = || -> Command { panic!("不用换，不拉") };
    let taken = taking_over(&root, || async { false }, never, &clock()).await;
    assert!(!taken.expect("不出错"));
    assert!(!spawn_lock_held(&root), "拉起锁放回去了");
}

/// 旧核心叫退以后：整段拿着拉起锁；等它放了锁，删掉它留下的「人停的」记号（这一版以前的核心不认 `handover`），才拉起新的。
#[tokio::test]
async fn the_old_core_is_waited_out_its_stop_mark_dropped_and_a_new_one_started() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let old = Lock::acquire(&root).expect("旧核心拿着锁");
    let asked = Arc::new(AtomicBool::new(false));
    let retire = {
        let (root, asked) = (root.clone(), Arc::clone(&asked));
        move || async move {
            assert!(spawn_lock_held(&root), "叫它退时拿着拉起锁");
            asked.store(true, Ordering::Relaxed);
            // 旧核心照人停的留下记号，过一会儿才走。
            crate::mark_stopped(&root).expect("写得进");
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                drop(old);
            });
            true
        }
    };
    let started = Instant::now();
    let launched = {
        let root = root.clone();
        move || {
            assert!(Lock::acquire(&root).is_ok(), "旧核心放了锁才拉");
            assert!(!root.run().join("stopped").exists(), "记号先删了");
            script("echo ready", "echo ready")
        }
    };
    let taken = taking_over(&root, retire, launched, &clock()).await;
    assert!(taken.expect("换得了"));
    assert!(asked.load(Ordering::Relaxed));
    assert!(started.elapsed() >= Duration::from_millis(300), "等它走了");
    assert!(!spawn_lock_held(&root), "拉起锁放回去了");
}

/// 新核心起不来的照它说的交回，同拉起。
#[tokio::test]
async fn a_new_core_that_refuses_is_reported() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let launched = || script("echo 'error boom'", "echo error boom");
    let taken = taking_over(&root, || async { true }, launched, &clock()).await;
    assert!(
        matches!(&taken, Err(StartError::Refused { reason, .. }) if reason == "boom"),
        "{taken:?}"
    );
}

/// 旧核心 60 秒内没走：不拉第二个，交回 `Timeout`。钟停住快进，不真等。
#[tokio::test(start_paused = true)]
async fn an_old_core_that_never_leaves_times_out() {
    let scratch = Scratch::new();
    let root = scratch.root();
    let _old = Lock::acquire(&root).expect("旧核心拿着锁");
    let never = || -> Command { panic!("旧核心没走，不拉") };
    let taken = taking_over(&root, || async { true }, never, &clock()).await;
    assert!(matches!(taken, Err(StartError::Timeout)), "{taken:?}");
}
