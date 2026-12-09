//! macOS 上核心让系统的分配器省着用内存（施工 LW-42，`internal/blueprint/heap.md`「省着用的分配器」）。
//!
//! **为什么。** macOS 的分配器为了多线程快，放掉的块留在手里等着复用，整页不还，`malloc_zone_pressure_relief`（LW-18）也只
//! 还得回一部分。分配器认环境变量 `MallocSpaceEfficient=1`（`man malloc`）：照省空间的路数放块、空了就还。2026-12-09 在 Mac
//! Studio（M4 Max，16 核，macOS 26.6）上量的：核心空闲时 `phys_footprint` 27 → 5.6 MB，16 个会话同时说完 320 轮以后约
//! 347 → 17 MB（施工单 `LW-42-macOS分配器和钥匙串.md`「量到的」）。
//!
//! **不设 `MallocMaxMagazines=1`。** LiteMiyu2 是两个一起设的（MC-4）；只留一份小块缓存，空闲时再少约 0.9 MB，可是 16 个会话
//! 同时忙时核心的 CPU 时间是不设时的 11 倍、每轮慢 5 倍多（多条线程抢同一份缓存的锁）。核心的工作线程照核数开，不能这样省。
//!
//! **怎么设。** 分配器在进程起来、头一次分配以前读环境变量，进程自己再设没用，所以和 glibc 的线程缓存一样由拉起核心的一方
//! 设在核心的环境里（`launch::vars`，`crates/miyu/src/tuned.rs`）：`miyu` 自己拉起核心时设在命令上；别的办法起的核心（launchd、
//! 人直接运行 `miyu core`）没带着，进核心之前带上它重新执行自己一次，进程号不变。
//!
//! **子进程不带。** 核心起的命令、MCP 服务、扩展不该跟着变：人在自己的终端里跑同一条命令是系统默认的样子。所以拉起的一方
//! 另设一个记号 [`MARK`]；核心进来以后头一件事（[`arrive`]，别的线程起来以前）看到记号，把记号和那一项从自己的环境里删掉，
//! 之后起的子进程拿到的环境和没设时一样。人自己设了 `MallocSpaceEfficient` 的照人的：不加、不删、不重新执行。

use std::ffi::OsString;
use std::sync::atomic::{AtomicBool, Ordering};

/// 拉起的一方设上的记号（环境变量的名字）：带着它进来的核心是照省着的设法起来的，进来以后连同 [`SETTING`] 一起从自己的
/// 环境里删掉。名字以 `MIYU_` 开头，万一没删掉也不传给命令（`miyu-basesystem` 的 `shell/env.rs`）。
pub const MARK: &str = "MIYU_THRIFTY_MALLOC";

/// 设给系统分配器的那一项：照省空间的路数放块、空了就还。
pub const SETTING: (&str, &str) = ("MallocSpaceEfficient", "1");

/// 这个进程是不是带着记号进来的（[`arrive`] 记下）。
static ARRIVED: AtomicBool = AtomicBool::new(false);

/// 拉起核心时要另外设上的（不看平台）：`env` 照名字读拉起的一方自己的环境变量。人自己设了 [`SETTING`] 的（设成空的也算）
/// 什么都不加，照人设的；没设的交回它加记号。分配器别的变量（`MallocMaxMagazines` 这些）不管，人设了的照样传下去。
pub(super) fn wanted(env: impl Fn(&str) -> Option<OsString>) -> Vec<(&'static str, OsString)> {
    if env(SETTING.0).is_some() {
        return Vec::new();
    }
    [SETTING, (MARK, "1")]
        .into_iter()
        .map(|(name, value)| (name, OsString::from(value)))
        .collect()
}

/// 核心进来时、起别的线程以前调一次（`crates/miyu/src/tuned.rs` 的 `relaunch`）：带着 [`MARK`] 的，把记号和 [`SETTING`]
/// 从自己的环境里删掉，交回真，调的一方不再重新执行；没带着的交回假。只在 macOS 上有这回事，别的平台交回假。
///
/// 已经有别的线程了的（调得太晚）不删：删环境变量和别的线程读环境变量撞上不安全。这时照样交回真，只是之后起的子进程也带着
/// 这一项。
pub fn arrive() -> bool {
    let arrived = cfg!(target_os = "macos") && std::env::var_os(MARK).is_some();
    if arrived {
        ARRIVED.store(true, Ordering::Relaxed);
        imp::forget();
    }
    arrived
}

/// 这个进程是不是照省着的设法起来的（[`arrive`] 看到了记号）：核心起来时记进 `DEBUG heap tuned` 的 `thrifty`。
pub fn arrived() -> bool {
    ARRIVED.load(Ordering::Relaxed)
}

#[cfg(target_os = "macos")]
mod imp {
    use std::os::raw::c_int;

    // 声明 libpthread 的一个函数（`pthread.h`，10.5 起）：这个进程起过别的线程没有，起过的交回非 0。
    #[allow(unsafe_code, reason = "声明 libpthread 的 pthread_is_threaded_np")]
    unsafe extern "C" {
        fn pthread_is_threaded_np() -> c_int;
    }

    /// 还只有主线程时，把记号和那一项从自己的环境里删掉；已经有别的线程的什么都不做。
    pub(super) fn forget() {
        // SAFETY: `pthread_is_threaded_np` 只读 libpthread 自己的一个标记，不碰调的一方的内存，不要参数。
        #[allow(unsafe_code, reason = "调 pthread_is_threaded_np，见上一行")]
        let threaded = unsafe { pthread_is_threaded_np() } != 0;
        if threaded {
            return;
        }
        for name in [super::MARK, super::SETTING.0] {
            // SAFETY: 上面刚问过，这个进程只有主线程，没有别的线程同时读写环境变量；名字是常量，不带 `=` 和零字节。
            #[allow(unsafe_code, reason = "删自己的环境变量，见上一行")]
            unsafe {
                std::env::remove_var(name);
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    /// 只有 macOS 上会带着记号进来（[`super::arrive`] 先判了平台），走不到。
    pub(super) fn forget() {}
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// 拉起的一方的环境是 `pairs` 时要另外设上的。
    fn wanted_with(pairs: &[(&str, &str)]) -> Vec<(&'static str, String)> {
        let env: BTreeMap<String, OsString> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_string(), OsString::from(value)))
            .collect();
        wanted(|name| env.get(name).cloned())
            .into_iter()
            .map(|(name, value)| (name, value.to_string_lossy().into_owned()))
            .collect()
    }

    #[test]
    fn the_setting_and_the_mark_are_set_when_unset() {
        let want = vec![
            ("MallocSpaceEfficient", "1".to_string()),
            (MARK, "1".to_string()),
        ];
        assert_eq!(wanted_with(&[]), want);
        assert_eq!(wanted_with(&[("PATH", "/usr/bin")]), want, "别的变量不碍事");
        assert_eq!(
            wanted_with(&[("MallocMaxMagazines", "4")]),
            want,
            "分配器别的变量不管"
        );
    }

    #[test]
    fn the_setting_the_person_made_is_left_alone() {
        assert!(wanted_with(&[("MallocSpaceEfficient", "0")]).is_empty());
        assert!(
            wanted_with(&[("MallocSpaceEfficient", "")]).is_empty(),
            "设成空的也算设了"
        );
    }

    /// 测试程序不是带着记号起来的（就算是，也已经有别的线程，不删）：交回假，环境不动。
    #[test]
    fn a_process_without_the_mark_has_not_arrived() {
        if std::env::var_os(MARK).is_none() {
            assert!(!arrive());
            assert!(!arrived());
        }
    }
}
