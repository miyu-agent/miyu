//! 核心带着分配器的几项环境变量起来：glibc 上是「线程缓存少留」的那一项（施工 LW-12，`internal/blueprint/heap.md`「线程缓存」），
//! macOS 上是「省着用的分配器」那一项（施工 LW-42，同一页「省着用的分配器」）。分配器只在进程起来时读它们，进程里改不了。
//!
//! - `miyu` 自己拉起核心时（界面顺带拉起、`miyu core start`）设在命令上（[`on`]），核心一起来就是调好的。
//! - 别的办法起的核心（systemd、launchd 这类托管的、人直接运行 `miyu core`）没带着：进核心之前把自己重新执行一遍、带上
//!   （[`relaunch`]）。重新执行不换进程号，标准输入输出照旧，托管的一方看到的还是同一个进程。带上了就不再重新执行。
//! - macOS 上带着记号进来的，先把记号和那一项从自己的环境里删掉（`miyu_heap::launch::arrive`），核心起的子进程不带。

use std::ffi::OsString;
use std::process::Command;

use miyu_heap::launch;

/// 这个进程起来时要补上的那几项；用不着的（不是 glibc、已经带着、人自己写了线程缓存留几块）是空的。
fn missing() -> Vec<(&'static str, OsString)> {
    launch::vars(|name| std::env::var_os(name))
}

/// 拉起核心的命令 `core` 带上那几项。
pub(crate) fn on(core: &mut Command) {
    core.envs(missing());
}

/// 前台跑核心之前调：没带着那几项的，照原样的参数重新执行自己、带上；换成了就不回来。换不成的（找不到自己在哪、系统不让）
/// 照原样往下跑，只是分配器照默认的来，核心起来那一行 `heap tuned` 的 `tunables` 里没有线程缓存那一项、`thrifty` 是假。
///
/// macOS 上带着记号进来的（[`on`] 设的、或者上一次重新执行带上的）先把记号和那一项从环境里删掉，不再重新执行：删掉以后再看
/// 「缺不缺」就又缺了，会一直重新执行下去。
pub(crate) fn relaunch() {
    if launch::arrive() {
        return;
    }
    let vars = missing();
    if !vars.is_empty() {
        again(vars);
    }
}

/// 带着 `vars` 重新执行自己：换成了不回来。
#[cfg(unix)]
fn again(vars: Vec<(&'static str, OsString)>) {
    use std::os::unix::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    // 回来了就是没换成：原因不在这里说，核心起来那一行如实记没调上。
    drop(
        Command::new(exe)
            .args(std::env::args_os().skip(1))
            .envs(vars)
            .exec(),
    );
}

/// 没有「换成另一个程序」这回事的平台：这里用的也不是 glibc，走不到。
#[cfg(not(unix))]
fn again(_: Vec<(&'static str, OsString)>) {}
