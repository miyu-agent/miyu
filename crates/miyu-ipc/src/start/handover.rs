//! 新版换下旧核心（施工 HO-1，`internal/blueprint/ipc.md`「接管」，2026-11-30 项目主人定 D-1「直接打断、重启」）。
//!
//! 升级以后磁盘上是新程序，旧核心却还开着：头照旧连得上、握得上手（协议 1 只加不改），旧核心就一直被用下去。新版的头连核心
//! 之前认出它比自己旧（`run/version`、握手的 `core.version`），叫它退下（`core.stop {"handover": true}`，不留「人停的」记号），
//! 再拉起磁盘上的自己。
//!
//! 整段拿着拉起锁 `run/spawn.lock`：别的头这时断线重连、或者也来接管，都等在拉起锁上，不会抢着拉起第二个。拿到锁以后才叫它退
//! （`retire`）：两个新版的头同时来接管，后拿到锁的那一个再看时核心已经是新的了，`retire` 交回假，什么都不做。
//!
//! 旧核心正在跑的回合不等：照它收到停的请求时的老规矩有计划地停下，跑到一半的记成「重启了」。

use std::fs::{File, TryLockError};
use std::process::Command;
use std::time::Duration;

use miyu_store::root::DataRoot;

use super::{spawn, spawn_lock_file};
use crate::error::StartError;
use crate::patience::{Clock, Patience, Slow};
use crate::ready::Ready;
use crate::{lock, stopped};

/// 叫旧核心退下以后最多等它放锁多久：同 `miyu core stop`。
const RETIRE: Duration = Duration::from_secs(60);

/// 换下旧核心：拿拉起锁，调 `retire` 叫它退下（交回假的是不用换了：核心已经不在、或者已经不旧，什么都不做，交回假）；等
/// `run/core.lock` 放开，最多 60 秒；删掉旧核心可能留下的「人停的」记号（这一版以前的核心不认 `handover`，照人停的留下它），
/// 照 `start` 拉起新的、等它说好了。拉起的交回真。等拉起锁、等拉起照 [`Patience`]，慢了叫一次 `slow`。
///
/// 要在 tokio 运行时里调（要开着 IO 和时钟）。
///
/// # Errors
///
/// 别的头拿着拉起锁太久（[`StartError::Busy`]）；旧核心 60 秒内没退（[`StartError::Timeout`]）；新核心起不来（同
/// [`crate::connect_or_start`]）；读写出错。
pub async fn hand_over<R, Fut>(
    root: &DataRoot,
    retire: R,
    start: impl FnOnce() -> Command,
    slow: Slow<'_>,
) -> Result<bool, StartError>
where
    R: FnOnce() -> Fut,
    Fut: Future<Output = bool>,
{
    taking_over(root, retire, start, &Clock::new(Patience::current(), slow)).await
}

/// 同 [`hand_over`]，照 `clock` 等：测试照它用短的耐心。
async fn taking_over<R, Fut>(
    root: &DataRoot,
    retire: R,
    start: impl FnOnce() -> Command,
    clock: &Clock<'_>,
) -> Result<bool, StartError>
where
    R: FnOnce() -> Fut,
    Fut: Future<Output = bool>,
{
    let _spawning = spawn_lock(root, clock).await?;
    if !retire().await {
        return Ok(false);
    }
    match tokio::time::timeout(RETIRE, lock::released(root)).await {
        Ok(released) => released?,
        Err(_) => return Err(StartError::Timeout),
    }
    stopped::clear(root)?;
    tracing::info!(target: "miyu::ipc", "handing over to a new core");
    match spawn::launch(start(), root.path(), clock).await? {
        // 拉起的那一个说已经有一个在跑：别的程序（服务管理器）抢先起了一个，它也是磁盘上的新程序。
        Ready::Ready | Ready::Running => Ok(true),
        Ready::Failed { code, reason } => Err(StartError::Refused { code, reason }),
    }
}

/// 拿拉起锁，不连核心：别的头拿着就歇一下再试，慢了叫一声，过了上限是 [`StartError::Busy`]。
async fn spawn_lock(root: &DataRoot, clock: &Clock<'_>) -> Result<File, StartError> {
    let file = spawn_lock_file(root)?;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if clock.expired() => return Err(StartError::Busy),
            Err(TryLockError::WouldBlock) => clock.pause().await,
            Err(TryLockError::Error(error)) => return Err(StartError::Io(error)),
        }
    }
}

#[cfg(test)]
mod tests;
