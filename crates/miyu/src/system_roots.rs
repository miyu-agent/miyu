//! 系统的根证书在子进程里读（施工 LW-43，`internal/blueprint/http.md`「客户端」第 2 条，`miyu_http::system_roots`）：这个程序
//! 自己就是那个子进程，头一个参数是 `__system-roots`。
//!
//! 只有 macOS 上的核心这样读：读钥匙串在读的那个进程里留下约 4 MB 还不回去的内存，核心常驻，不该背着。别的平台读的是几个文件，
//! 照旧在进程里读；一下就完的命令也照旧。

use std::ffi::OsString;
use std::process::ExitCode;

/// 是读根证书的子进程的（头一个参数是 `__system-roots`、后面什么都没有），读完写到标准输出，交回退出码；别的交回 `None`。
pub(crate) fn asked(args: &[OsString]) -> Option<ExitCode> {
    match args {
        [_, word] if word == miyu_http::system_roots::ARG => {}
        _ => return None,
    }
    let served = miyu_http::system_roots::serve(&mut std::io::stdout().lock());
    Some(match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    })
}

/// 进核心之前调：macOS 上记下这个程序，核心第一次验对方的证书时起它读根证书。找不到自己在哪的照旧在进程里读。
pub(crate) fn install() {
    if cfg!(target_os = "macos")
        && let Ok(me) = std::env::current_exe()
    {
        miyu_http::system_roots::install(me);
    }
}
