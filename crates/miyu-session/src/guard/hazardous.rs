//! 认出了毁灭性命令的怎么判（施工 5-17、SEC-8，D-1 从 `guard.rs` 挪出来）：拒。报路径的调用问人、提放行规则的那一路随私密
//! 目录去掉了（施工 PV-RM），问人的那几种施工 SEC-8 去掉了。

use miyu_kernel::session::Verdict;
use miyu_kernel::tool::Worded;

/// 认出了毁灭性命令的（施工 5-17）：原来就拒的照拒，写给她的那一句不换；别的拒，写给她工具交的那一句。
pub(super) fn hazardous(verdict: Verdict, refusal: Worded) -> Verdict {
    match verdict {
        denied @ Verdict::Deny { .. } => denied,
        _ => super::deny(refusal),
    }
}
