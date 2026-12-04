//! 扩展、MCP 服务的标准错误（施工 9-4 上，`internal/blueprint/extensions.md`「怎么走」第 1 条；施工 AUD-8，审计 M-7）：接一根
//! 管道，核心一行行读出来写进 `var/log/<编号>/stderr`（MCP 服务是 `var/log/mcp/<服务名>.stderr`），按大小轮换：满 [`LIMIT`]
//! 换一份，换下的是旁边的 `<文件>.1`，只留这一份（[`miyu_log::RotatingFile`]，和 `core.log` 一样大、一样的换法）。原来直接
//! 接在文件上、只在拉起前看一次大小，对面一直写就一直长；现在一个服务在盘上最多两份。停下了的，状态里给最后几行。

#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Child;
use tokio::task::JoinHandle;

use miyu_log::{RotatingFile, Sink};

use crate::Core;

/// 一份满多少字节换下一份：同 `core.log`（`28-运行日志.md` 第一节）。
pub(crate) const LIMIT: u64 = miyu_log::LIMIT;

/// 正在写的之外留几份：一份，`<文件>.1`。一个服务一份，几十个服务也只是几百 MiB 的上限，最近的那几行才是要看的。
const KEEP: usize = 1;

/// 一行最长多少字节：一直不换行的照这么长切开写，读的一头不攒没完没了的一行。
const LINE: usize = 64 * 1024;

/// 进程退出以后，最多再等它的标准错误读完多久：还拿着管道的孙进程不等（同后台命令）。
const DRAIN: Duration = Duration::from_millis(500);

/// 状态里给最后几行。
const LINES: usize = 20;

/// 状态里最多给多少字节：4 KiB。
const BYTES: u64 = 4096;

/// 包 `id` 的标准错误的文件。
pub(super) fn path(core: &Core, id: &str) -> PathBuf {
    core.root.extension_stderr(id)
}

/// 打开 `path` 接着写：目录没有的建（只在数据根里建，数据根没了的不建回来，施工 TMP-1），满了换一份（[`LIMIT`]、[`KEEP`]）。
/// 拉起的进程的标准错误经 [`pump`] 写进来；起不来的原话、网址的服务出的错，各自开一份写一行。
///
/// # Errors
///
/// 建不了目录、打不开文件。
pub(crate) fn open(path: &Path) -> io::Result<RotatingFile> {
    let (Some(dir), Some(name)) = (
        path.parent(),
        path.file_name().and_then(|name| name.to_str()),
    ) else {
        return Err(io::Error::other("not a log file path"));
    };
    miyu_store::root::create_inside(dir)?;
    RotatingFile::open_file(dir, name, LIMIT, KEEP)
}

/// 读标准错误的那一头：进程退出以后等它读完（[`Pump::drained`]），停下的状态才照文件给最后几行。
#[derive(Debug, Default)]
pub(crate) struct Pump(Option<JoinHandle<()>>);

impl Pump {
    /// 等它读完，最多 [`DRAIN`]。等过了的再等什么都不做。
    pub(crate) async fn drained(&mut self) {
        if let Some(reading) = self.0.take()
            && tokio::time::timeout(DRAIN, reading).await.is_err()
        {
            tracing::debug!(target: super::TARGET, "stderr still open after the process ended");
        }
    }
}

/// 拉起了的 `child` 的标准错误（起的时候接了管道）一行行写进 `log`，直到对面关了。要在 tokio 里调。
pub(crate) fn pump(child: &mut Child, log: RotatingFile) -> Pump {
    Pump(
        child
            .stderr
            .take()
            .map(|source| tokio::spawn(copy(source, log))),
    )
}

/// 从 `source` 一段段读，照换行切成行写进 `log`；一直不换行的满 [`LINE`] 字节切一次；对面关了、读不下去了，剩下的半行也写。
/// 解不开的字节换成 `�`。
async fn copy(mut source: impl AsyncRead + Unpin, log: RotatingFile) {
    let mut buffer = vec![0u8; 64 * 1024];
    let mut line: Vec<u8> = Vec::new();
    loop {
        let read = match source.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        for piece in buffer[..read].split_inclusive(|byte| *byte == b'\n') {
            let (mut text, whole) = match piece.strip_suffix(b"\n") {
                Some(text) => (text, true),
                None => (piece, false),
            };
            while line.len() + text.len() > LINE {
                let (now, later) = text.split_at(LINE - line.len());
                line.extend_from_slice(now);
                log.write_line(&String::from_utf8_lossy(&line));
                line.clear();
                text = later;
            }
            line.extend_from_slice(text);
            if whole {
                log.write_line(&String::from_utf8_lossy(&line));
                line.clear();
            }
        }
    }
    if !line.is_empty() {
        log.write_line(&String::from_utf8_lossy(&line));
    }
}

/// `path` 最后 [`LINES`] 行，最多 [`BYTES`] 字节，从中间截的去掉截了半截的那一行；没有、空的、读不了的没有。
pub(super) fn tail(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let start = length.saturating_sub(BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let whole = match start {
        0 => &text[..],
        _ => text.split_once('\n').map_or("", |(_, rest)| rest),
    };
    let lines: Vec<&str> = whole.lines().collect();
    let kept = lines[lines.len().saturating_sub(LINES)..].join("\n");
    (!kept.trim().is_empty()).then_some(kept)
}
