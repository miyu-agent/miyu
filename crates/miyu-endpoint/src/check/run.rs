//! 跑包自己的检查（施工 9-2，`internal/blueprint/packages.md`「格式」第 2 条、「怎么走」）：照核心起来时读到的清单，有
//! `[check]` 的每个包跑 `<程序> <args…>`。程序找包文件夹的 `bin/`、`miyu` 旁边的（`miyu_store::packages::locate`），标准输入是
//! 空的、环境照核心的，最多等 [`LIMIT`]。标准输出一行一个 JSON，照 `check` 回应的格子收；退出码 0、1 是正常的。跑不起来、
//! 别的退出码、到时没完的报一条 `check_failed`，程序没找到的报 `check_unavailable`，有看不懂的行的报 `check_output`，都是
//! 警告。

use std::io::Read;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use miyu_store::human::Human;
use miyu_store::packages::Launch;

use crate::Core;

/// 一个包的检查最多等多久。
const LIMIT: Duration = Duration::from_secs(30);

/// 检查退了以后，读它输出的线程最多再等多久（施工 LW-40）：它放到后台的进程还拿着标准输出的不等，同后台命令（`jobs/run.rs`）。
const DRAIN: Duration = Duration::from_millis(500);

/// 一个包的检查最多收多少字节的输出：多的不读。
const OUTPUT_BYTES: u64 = 1 << 20;

/// 跑一次的结果。
#[derive(Debug, PartialEq, Eq)]
enum Ran {
    /// 跑完了：退出码（被信号杀掉的没有）、标准输出。
    Exited(Option<i32>, String),
    /// 到时没完，杀掉了。
    TimedOut,
    /// 起不来、等不了：原因。
    Failed(String),
}

/// 跑每一个有 `[check]` 的包，交回它们报的和跑的时候出的问题，照编号的先后。
pub(super) async fn packages(core: &Core, words: &Human) -> Vec<Value> {
    let main = std::env::current_exe().unwrap_or_else(|_| "miyu".into());
    let mut problems = Vec::new();
    for found in core.system_packages().iter() {
        let Ok(manifest) = &found.read else {
            continue;
        };
        let (Some(command), Some(check)) = (manifest.command(), &manifest.check) else {
            continue;
        };
        let file = super::shown(core, &found.path);
        let Some(launch) = found.program(&command.program, &main) else {
            problems.push(trouble(words, &file, "check_unavailable", &command.program));
            continue;
        };
        let args = check.args.clone();
        let ran = tokio::task::spawn_blocking(move || run(&launch, &args, LIMIT))
            .await
            .unwrap_or_else(|_| Ran::Failed("the check did not finish".to_string()));
        problems.extend(read(words, &file, ran));
    }
    problems
}

/// 一个包跑的结果换成几条问题。
fn read(words: &Human, file: &str, ran: Ran) -> Vec<Value> {
    let output = match ran {
        Ran::Exited(Some(0 | 1), output) => output,
        Ran::Exited(Some(code), _) => {
            return vec![trouble(
                words,
                file,
                "check_failed",
                &format!("exit code {code}"),
            )];
        }
        Ran::Exited(None, _) => {
            return vec![trouble(words, file, "check_failed", "killed by a signal")];
        }
        Ran::TimedOut => return vec![trouble(words, file, "check_failed", "timed out")],
        Ran::Failed(why) => return vec![trouble(words, file, "check_failed", &why)],
    };
    let mut problems = Vec::new();
    let mut unreadable = 0;
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        match problem(line) {
            Some(problem) => problems.push(problem),
            None => unreadable += 1,
        }
    }
    if unreadable > 0 {
        problems.push(trouble(
            words,
            file,
            "check_output",
            &unreadable.to_string(),
        ));
    }
    problems
}

/// 一行输出换成一条问题：`kind`、`file`、`message` 是字，`level` 是 `error` 或 `warning`；`line`、`column` 是正整数，`code`、
/// `key`、`rule`、`source` 是字，有的才收。别的格不收。不合的是没有。
fn problem(line: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(line).ok()?;
    let object = value.as_object()?;
    let mut out = Map::new();
    for key in ["kind", "file", "message"] {
        out.insert(key.to_string(), json!(object.get(key)?.as_str()?));
    }
    let level = object.get("level")?.as_str()?;
    if !matches!(level, "error" | "warning") {
        return None;
    }
    out.insert("level".to_string(), json!(level));
    for key in ["line", "column"] {
        if let Some(value) = object.get(key) {
            out.insert(key.to_string(), json!(value.as_u64().filter(|n| *n > 0)?));
        }
    }
    for key in ["code", "key", "rule", "source"] {
        if let Some(value) = object.get(key) {
            out.insert(key.to_string(), json!(value.as_str()?));
        }
    }
    Some(Value::Object(out))
}

/// 跑的时候出的问题：一条警告，种类 `package`，文件是清单，话照 `package-problems/<code>`。
fn trouble(words: &Human, file: &str, code: &str, detail: &str) -> Value {
    let message =
        crate::packages::sentence(words, code, detail).unwrap_or_else(|| detail.to_string());
    json!({"kind": "package", "file": file, "code": code, "level": "warning", "message": message})
}

/// 照 `launch` 跑、后面接 `args…`（Windows 上照 `#!` 起的是解释器加脚本，施工 X-34）：标准输入是空的，标准错误不要，标准输出
/// 最多收 [`OUTPUT_BYTES`]；最多等 `limit`，到时杀掉。
fn run(launch: &Launch, args: &[String], limit: Duration) -> Ran {
    let spawned = launch
        .command()
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return Ran::Failed(error.to_string()),
    };
    let read = Arc::new(Mutex::new(Vec::new()));
    let (finished, ended) = mpsc::channel();
    if let Some(stdout) = child.stdout.take() {
        let read = Arc::clone(&read);
        // 读完了送一声；放到后台的进程拿着管道的，这个线程等它关了才走，没人等它（施工 LW-40）。
        std::thread::spawn(move || {
            collect(stdout.take(OUTPUT_BYTES), &read);
            if finished.send(()).is_err() {
                // 等的一方已经不等了：照它读到的收过了。
            }
        });
    }
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // 程序退了，输出最多再等 [`DRAIN`]：它放到后台的进程继承了标准输出的，管道一直不到结尾（施工 LW-40）。
                if ended.recv_timeout(DRAIN).is_err() {
                    // 等不到的照已经读到的收。
                }
                return Ran::Exited(status.code(), text_of(&read));
            }
            Ok(None) if Instant::now() >= deadline => {
                if child.kill().is_err() || child.wait().is_err() {
                    // 杀不掉、等不到的也只能这样：照到时没完报。
                }
                return Ran::TimedOut;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(error) => return Ran::Failed(error.to_string()),
        }
    }
}

/// 一块块读到结尾，读到的接进 `read`：读不下去的读到哪算哪。
fn collect(mut from: impl Read, read: &Mutex<Vec<u8>>) {
    let mut buffer = [0_u8; 8192];
    loop {
        match from.read(&mut buffer) {
            Ok(0) => return,
            Ok(n) => lock(read).extend_from_slice(&buffer[..n]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

/// 读到的输出：不是 UTF-8 的只要前面是 UTF-8 的那一截（读到哪算哪）。
fn text_of(read: &Mutex<Vec<u8>>) -> String {
    let bytes = std::mem::take(&mut *lock(read));
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            let valid = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(valid);
            String::from_utf8(bytes).unwrap_or_default()
        }
    }
}

/// 拿锁：读的线程 panic 了也照样拿。
fn lock(read: &Mutex<Vec<u8>>) -> MutexGuard<'_, Vec<u8>> {
    read.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
