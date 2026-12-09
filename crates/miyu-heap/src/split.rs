//! Linux、Android 上启动时把代码段（`PF_X`）和纯只读段（`PF_R`）的映射切成小段（照 litemiyu2 VS-1 / e072c627）。
//!
//! Linux 缺页时会连带映射周围 64 KiB（`do_fault_around`），7.x 内核对页缓存里的大页块（large folio）更会整块映射
//! （256 KiB 到 1 MiB），但两者都不跨越 VMA 边界。通过 `getauxval` 找到自身 ELF 的 `PT_LOAD` 段，隔段打上
//! `MADV_DONTDUMP` 让相邻两段 `vm_flags` 不同从而阻止内核合并，缺页时最多只带进当前这一小段；任意一步失败时用
//! `MADV_DODUMP` 全部撤回、照原样运行。

/// 代码段（`PF_X`）每段的目标长度（字节）。
pub const SEGMENT: usize = 16 * 1024;

/// 纯只读段（`PF_R`，无写、无执行）每段的目标长度（字节）。
pub const RO_SEGMENT: usize = 8 * 1024;

#[cfg(any(target_os = "linux", target_os = "android"))]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::{RO_SEGMENT, SEGMENT};

    const PT_LOAD: u32 = 1;
    const PT_PHDR: u32 = 6;
    const PF_X: u32 = 1;
    const PF_W: u32 = 2;

    #[cfg(target_pointer_width = "64")]
    type Phdr = libc::Elf64_Phdr;
    #[cfg(target_pointer_width = "32")]
    type Phdr = libc::Elf32_Phdr;

    /// 进程生命周期内只切一次，避免重复 `madvise`。
    static SPLIT: AtomicBool = AtomicBool::new(false);

    /// 把自身的代码段（每段 [`SEGMENT`]）和纯只读段（每段 [`RO_SEGMENT`]）切成小段。
    /// 应在主线程起其他线程之前调用；交回切成的总段数，未切或失败撤回时交回 `None`。
    pub(super) fn split_code() -> Option<usize> {
        if SPLIT.swap(true, Ordering::Relaxed) {
            return None;
        }
        let page = aux(libc::AT_PAGESZ);
        if page == 0 || !page.is_power_of_two() {
            return None;
        }
        let table = phdrs()?;
        let phdr = table.iter().find(|p| p.p_type == PT_PHDR)?;
        let bias = (table.as_ptr() as usize).wrapping_sub(usize::try_from(phdr.p_vaddr).ok()?);
        let mut total = 0usize;
        for p in table.iter().filter(|p| p.p_type == PT_LOAD) {
            let step = if p.p_flags & PF_X != 0 {
                SEGMENT
            } else if p.p_flags & (PF_W | PF_X) == 0 {
                RO_SEGMENT
            } else {
                continue;
            };
            let Some((start, end)) = load_range(p, bias, page) else {
                continue;
            };
            if let Some(pieces) = split_range(start, end, step.div_ceil(page) * page) {
                total += pieces;
            }
        }
        (total > 0).then_some(total)
    }

    fn split_range(start: usize, end: usize, seg: usize) -> Option<usize> {
        let Some(mut at) = (start + 1).checked_next_multiple_of(seg) else {
            return Some(1);
        };
        let mut pieces = 1;
        while at < end {
            let len = seg.min(end - at);
            if !advise(at, len, libc::MADV_DONTDUMP) {
                let _ = advise(start, end - start, libc::MADV_DODUMP);
                return None;
            }
            pieces += 1;
            at += len;
            if at < end {
                pieces += 1;
                at += seg.min(end - at);
            }
        }
        Some(pieces)
    }

    fn aux(kind: libc::c_ulong) -> usize {
        #[allow(
            unsafe_code,
            reason = "调 libc 的 getauxval 读 ELF 程序头信息，见下一行"
        )]
        // SAFETY: `getauxval` 只读内核在启动时交给进程的辅助向量，无该项时返回 0。
        let value = unsafe { libc::getauxval(kind) };
        usize::try_from(value).unwrap_or(0)
    }

    fn phdrs() -> Option<&'static [Phdr]> {
        let at = aux(libc::AT_PHDR);
        let count = aux(libc::AT_PHNUM);
        if at == 0 || count == 0 || !at.is_multiple_of(std::mem::align_of::<Phdr>()) {
            return None;
        }
        #[allow(
            unsafe_code,
            reason = "把内核提供的 ELF 程序头表作为只读切片读取，见下一行"
        )]
        // SAFETY: `AT_PHDR` 与 `AT_PHNUM` 由内核在装载 ELF 时写入，指向进程只读映射中的程序头表，
        // 整个进程生命周期内有效且不可变；上方已校验非空且满足对齐。
        Some(unsafe { std::slice::from_raw_parts(at as *const Phdr, count) })
    }

    fn load_range(p: &Phdr, bias: usize, page: usize) -> Option<(usize, usize)> {
        let lo = bias.wrapping_add(usize::try_from(p.p_vaddr).ok()?);
        let hi = lo.checked_add(usize::try_from(p.p_memsz).ok()?)?;
        let start = lo & !(page - 1);
        let end = hi.checked_add(page - 1)? & !(page - 1);
        (end > start).then_some((start, end))
    }

    fn advise(at: usize, len: usize, how: libc::c_int) -> bool {
        #[allow(
            unsafe_code,
            reason = "调 libc 的 madvise 切分自身只读/代码段 VMA，见下一行"
        )]
        // SAFETY: `at..at+len` 来自进程自身有效映射的 `PT_LOAD` 段且按页对齐，
        // `MADV_DONTDUMP` / `MADV_DODUMP` 仅改变 core dump 标记，不修改映射内容或权限。
        let rc = unsafe { libc::madvise(at as *mut c_void, len, how) };
        rc == 0
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
mod imp {
    pub(super) fn split_code() -> Option<usize> {
        None
    }
}

/// 在 Linux、Android 上把自身代码段（16 KiB）和纯只读段（8 KiB）切成小段以减少缺页连带映射；
/// 进程内仅生效一次，其他平台不做任何事并返回 `None`。
pub fn split_code() -> Option<usize> {
    imp::split_code()
}

#[cfg(all(test, any(target_os = "linux", target_os = "android")))]
mod tests {
    use super::*;

    /// 同一个测试程序里 `tune()` 的测试可能先切过（切只做一次，再调交回 `None`）：不照这一次交回的判断，照映射数判断，
    /// 和测试的先后无关（LW-38 合并后并着跑偶发红）。
    #[test]
    fn splits_executable_and_rodata_segments_once() {
        let _ = split_code();
        assert_eq!(split_code(), None, "重复调用不重复切分");
        let exe = std::fs::read_link("/proc/self/exe").expect("读得到自己的程序");
        let exe = exe.to_string_lossy();
        let maps = std::fs::read_to_string("/proc/self/maps").expect("读得到映射");
        let own = maps
            .lines()
            .filter(|line| line.ends_with(exe.as_ref()))
            .filter(|line| line.contains(" r-xp ") || line.contains(" r--p "))
            .count();
        assert!(
            own > 4,
            "Linux 上代码段与只读段应切成多段，自己的 r-xp/r--p 映射只有 {own} 块"
        );
    }
}
