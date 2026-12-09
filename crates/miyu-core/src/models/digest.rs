//! 以前的程序在缓存里留下的原文改存成整理好的一份（施工 LW-39，`internal/blueprint/models.md`「怎么走」第二条第 2 条）：读到
//! 原文的那一次照原文解，另起线程照存法写整理好的一份（[`super::catalog::compact`]）、删掉原文，下次起来直接读整理好的。
//! 写的线程登记下来，核心放锁之前等它写完（施工 TMP-1 补2，`crate::pending`）。

use std::path::PathBuf;

use miyu_models::catalog::Catalog;

use super::catalog::{BODY_OF, FILE, compact};
use crate::TARGET;

/// 测试里让写盘的线程先睡一会儿再写（施工 TMP-1 补2）：像门禁满载时那样晚到，看核心放锁之前等不等它。
#[cfg(test)]
pub(crate) static SLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 另起一个线程把 `catalog` 整理好写进缓存目录 `cache`、再删掉原文：先写到旁边、再换过去，写好了才删，任何时候至少有一份。
/// 写不成的记一行 `DEBUG`，下次照原文再解。交回那个线程（起不来的没有）。`writing` 拿到写完才放，核心放锁之前等它（施工
/// TMP-3、CS-8）。
pub(crate) fn keep(
    cache: PathBuf,
    catalog: Catalog,
    writing: crate::pending::Writing,
) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("catalog-digest".to_string())
        .spawn(move || {
            let _writing = writing;
            #[cfg(test)]
            if SLOW.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            let text = catalog.digest(BODY_OF);
            let temp = cache.join(temp_name());
            let written = std::fs::write(&temp, text)
                .and_then(|()| std::fs::rename(&temp, compact(&cache)))
                .and_then(|()| std::fs::remove_file(cache.join(FILE)));
            if let Err(error) = written {
                tracing::debug!(target: TARGET, error = %error, "catalog digest not written");
            }
        })
        .ok()
}

/// 先写到旁边的那个文件的名字：进程号加一个进程内的计数（审计 #031 第 3 条，施工 AU-P1）。两个写盘的线程同时在写的，各写
/// 各的，不往同一个文件里交替写、再把写了一半的换过去。
fn temp_name() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{FILE}.{}.{n}.tmp", std::process::id())
}

#[cfg(test)]
mod tests;
