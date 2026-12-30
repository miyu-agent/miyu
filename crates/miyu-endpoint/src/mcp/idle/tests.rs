//! 按需服务生命周期里的等待和关闭（施工 LL-2）。

use super::*;

#[tokio::test]
async fn a_closed_generation_rejects_new_calls_and_unblocks_old_waiters() {
    let idle = Idle::new(true);
    let waiting = idle.acquire().unwrap();
    assert!(idle.wake().await);
    idle.close();
    assert!(waiting.client().await.is_none());
    assert!(idle.acquire().is_none());
    drop(waiting);
    assert!(idle.acquire().is_none());
    assert!(!idle.wake().await);
    assert_eq!(idle.state.borrow().calls, 0);
}

#[tokio::test]
async fn a_cancelled_waiter_does_not_start_or_keep_the_process_awake() {
    let idle = Idle::new(true);
    drop(idle.acquire().unwrap());
    let waking = idle.wake();
    tokio::pin!(waking);
    tokio::select! {
        biased;
        started = &mut waking => panic!("cancelled call woke service: {started}"),
        () = tokio::task::yield_now() => {}
    }
    let _waiting = idle.acquire().unwrap();
    assert!(waking.await);
}
