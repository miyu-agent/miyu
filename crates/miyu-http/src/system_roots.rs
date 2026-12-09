//! 系统的根证书可以在子进程里读（施工 LW-43，`internal/blueprint/http.md`「客户端」第 2 条）。
//!
//! **为什么。** macOS 上 `rustls-native-certs` 读的是钥匙串里的信任设置（Security 框架）。LiteMiyu2 在 Mac Studio
//! （macOS 26.6）上量过（KC-1）：在进程里读一次（157 张、一次约 90 ms），分配器的小块区多出 3.5 MB 还不回去的脏页（Security
//! 留着的钥匙串、数据库对象，加上读完放掉、散在还有活块的页里的小块），连同多出来的几条线程，进程的 `phys_footprint` 多
//! 3.9 MB，`malloc_zone_pressure_relief` 交回 0 字节。核心常驻，第一次连 HTTPS 以后一直背着。挪到一个读完就退的子进程里读，
//! 核心只收证书的字节。
//!
//! **怎么读。** 子进程就是 `miyu` 自己，头一个参数是 [`ARG`]（`crates/miyu/src/main.rs` 认它，调 [`serve`]）：调的是同一个
//! `rustls_native_certs::load_native_certs`，同一个用户、同一份环境（`SSL_CERT_FILE`、`SSL_CERT_DIR` 也照它的规矩认），读到的
//! 证书和在进程里读的一样，经标准输出交回。格式：头一行 [`HEADER`]，接着每张四个字节的长度（大端）加证书本身，长度 0 收尾。
//!
//! **谁用。** 核心起来时照 [`install`] 记下子进程的程序（只在 macOS 上，`crates/miyu/src/system_roots.rs`）；`tls.rs` 第一次验
//! 对方的证书时调 `native`。没记下的（别的平台、别的程序、测试）照旧在进程里读。子进程起不来、退出码不是 0、[`TIMEOUT`] 里
//! 没读完、交回的不对，都记一行 `WARN`，退回在进程里读：证书照旧读得到，只是没省下。

use std::fmt;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use rustls::pki_types::CertificateDer;

/// 子进程认的头一个参数。
pub const ARG: &str = "__system-roots";

/// 交回的头一行：格式改了换后面的数，两边对不上的当失败（升级换了程序、核心还是旧的那一个时）。
pub const HEADER: &[u8] = b"miyu-system-roots 1\n";

/// 最多等子进程多久：在进程里读一次约 90 ms，子进程连起程序也就再多十几毫秒；卡住的到点杀掉。
pub const TIMEOUT: Duration = Duration::from_secs(5);

/// 最多几张、一张最大多少、一共最多多少字节：Mac Studio 上 157 张、DER 共 168.6 kB，上限留得很宽，只防交回个没完。
const MOST: usize = 4096;
const LARGEST: usize = 64 * 1024;
const TOTAL: usize = 8 * 1024 * 1024;

/// 子进程的程序（[`install`] 记下的）。
static PROGRAM: OnceLock<PathBuf> = OnceLock::new();

/// 往后读系统的根证书改由 `program`（带上 [`ARG`]）在子进程里读。只认第一次记下的。`program` 得认得 [`ARG`]：认不得的
/// （退出码不是 0、交回的不对）照样退回在进程里读。
pub fn install(program: PathBuf) {
    PROGRAM.get_or_init(|| program);
}

/// 子进程这一头：读系统的根证书（和在进程里读的同一个函数），照 [`HEADER`] 的格式写到 `out`。读不懂的那一张、读的时候出的
/// 错同在进程里读一样不管：交回读到了的。
///
/// # Errors
///
/// 写不进 `out`。
pub fn serve(out: &mut impl Write) -> io::Result<()> {
    out.write_all(&encode(&rustls_native_certs::load_native_certs().certs))?;
    out.flush()
}

/// 在子进程里读一次：起 `program`，带上 [`ARG`]，最多等 [`TIMEOUT`]。
///
/// # Errors
///
/// 起不来、退出码不是 0、到点没读完、交回的太长或者不合格式（[`Failed`]）。
pub fn read_with(program: &Path) -> Result<Vec<CertificateDer<'static>>, Failed> {
    let mut command = Command::new(program);
    command.arg(ARG);
    fetch(command, TIMEOUT)
}

/// 系统的根证书：[`install`] 记下了程序的在子进程里读，读不成的记一行、退回在进程里读；没记下的在进程里读。
pub(crate) fn native() -> Vec<CertificateDer<'static>> {
    if let Some(program) = PROGRAM.get() {
        match read_with(program) {
            Ok(certs) => return certs,
            Err(error) => {
                tracing::warn!(target: "miyu::http", error = %error, "system roots read here");
            }
        }
    }
    rustls_native_certs::load_native_certs().certs
}

/// 在子进程里没读成：为什么。
#[derive(Debug)]
pub enum Failed {
    /// 起不来。
    Spawn(io::Error),
    /// 读它的输出、等它退出时出错。
    Io(io::Error),
    /// 退出码不是 0。
    Exited(ExitStatus),
    /// 到点没读完，杀掉了。
    TimedOut,
    /// 交回的超过 8 MiB，杀掉了。
    TooLong,
    /// 交回的不合格式：哪里不对。
    Bad(&'static str),
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failed::Spawn(error) => write!(f, "not started: {error}"),
            Failed::Io(error) => write!(f, "not read: {error}"),
            Failed::Exited(status) => write!(f, "exited: {status}"),
            Failed::TimedOut => write!(f, "timed out after {} seconds", TIMEOUT.as_secs()),
            Failed::TooLong => write!(f, "over {TOTAL} bytes"),
            Failed::Bad(what) => write!(f, "bad output: {what}"),
        }
    }
}

/// 起 `command`，在 `timeout` 里读完它的标准输出、等它退出，解出证书。没在时限里读完、读出来太长的杀掉它。
fn fetch(mut command: Command, timeout: Duration) -> Result<Vec<CertificateDer<'static>>, Failed> {
    let until = Instant::now() + timeout;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(Failed::Spawn)?;
    let Some(stdout) = child.stdout.take() else {
        stop(&mut child);
        return Err(Failed::Io(io::Error::other("no stdout")));
    };
    // 另起一条线程读：读要等，等不能没有时限。到点杀掉子进程，它的标准输出关了，这条线程读到结尾自己退。
    let (sent, got) = mpsc::channel();
    let reader = std::thread::Builder::new()
        .name("miyu-roots".to_string())
        .spawn(move || {
            let mut bytes = Vec::new();
            let read = stdout.take(TOTAL as u64 + 1).read_to_end(&mut bytes);
            drop(sent.send(read.map(|_| bytes)));
        });
    if let Err(error) = reader {
        stop(&mut child);
        return Err(Failed::Io(error));
    }
    let bytes = match got.recv_timeout(until.saturating_duration_since(Instant::now())) {
        Ok(Ok(bytes)) if bytes.len() <= TOTAL => bytes,
        failed => {
            stop(&mut child);
            return Err(match failed {
                Ok(Ok(_)) => Failed::TooLong,
                Ok(Err(error)) => Failed::Io(error),
                Err(_) => Failed::TimedOut,
            });
        }
    };
    let status = exited(&mut child, until)?;
    if !status.success() {
        return Err(Failed::Exited(status));
    }
    decode(&bytes).map_err(Failed::Bad)
}

/// 等 `child` 退出，最多等到 `until`，到点杀掉。它的标准输出已经读到了结尾，正常的这时已经退了或者马上退。
fn exited(child: &mut Child, until: Instant) -> Result<ExitStatus, Failed> {
    loop {
        if let Some(status) = child.try_wait().map_err(Failed::Io)? {
            return Ok(status);
        }
        if Instant::now() >= until {
            stop(child);
            return Err(Failed::TimedOut);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 杀掉、收掉：已经退了的杀不了不算错，收不了的也没有别的可做。
fn stop(child: &mut Child) {
    drop(child.kill());
    drop(child.wait());
}

/// 照 [`HEADER`] 的格式写：空的那一张跳过（长度 0 是收尾）。
fn encode(certs: &[CertificateDer<'_>]) -> Vec<u8> {
    let mut out = HEADER.to_vec();
    for cert in certs {
        let Ok(length) = u32::try_from(cert.len()) else {
            continue;
        };
        if length > 0 {
            out.extend_from_slice(&length.to_be_bytes());
            out.extend_from_slice(cert);
        }
    }
    out.extend_from_slice(&0_u32.to_be_bytes());
    out
}

/// 照 [`HEADER`] 的格式读。头一行对不上、截断了、收尾以后还有字节、一张超过 64 KiB、超过 4096 张的都不认。
fn decode(bytes: &[u8]) -> Result<Vec<CertificateDer<'static>>, &'static str> {
    let mut rest = bytes.strip_prefix(HEADER).ok_or("header")?;
    let mut certs = Vec::new();
    loop {
        let (length, after) = rest.split_first_chunk::<4>().ok_or("truncated")?;
        let length = usize::try_from(u32::from_be_bytes(*length)).map_err(|_| "too large")?;
        if length == 0 {
            return match after.is_empty() {
                true => Ok(certs),
                false => Err("bytes after the end"),
            };
        }
        if length > LARGEST {
            return Err("too large");
        }
        if certs.len() == MOST {
            return Err("too many");
        }
        let (cert, after) = after.split_at_checked(length).ok_or("truncated")?;
        certs.push(CertificateDer::from(cert.to_vec()));
        rest = after;
    }
}

#[cfg(test)]
mod tests;
