//! 给人跑一条命令（施工 SH-1 上，设计 `57-人在会话里跑命令.md` 第二节第 1 条，[`miyu_tool::Tool::run_for_person`]）：**只给人
//! 用**，核心只在收到人发的 `session.send {shell: true}` 时调，她的调用走 `run` 碰不到。
//!
//! 和她的前台调用同一个程序、同一套挑过的环境变量、同一个起法和截法；不同的几样是给她设的挡，人打的不管（2026-11-03 项目主人
//! 当面定）：不套沙盒、不开 `miyu call` 的通道、不拦干等的
//! `sleep`、不限时（施工 TO-1，2026-12-07 项目主人定：时限是给她设的，人在的话卡住了人自己会打断；原来 120 秒整组杀）、不看她看过的
//! 文件改没改。人打断时（[`Halt`]）整组杀，交回到这时的输出。
//!
//! 读到的输出边跑边交给核心（施工 BG-1，[`PersonLive`]，头读 `shell.output` 看）：照后台命令的规矩换好行尾，不截。

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use miyu_tool::{Exit, Halt, PersonCommand, PersonEnd, PersonLive, PersonRun, PersonRunning, Stop};

use super::output::{Capture, Crlf, Shown};
use super::process::{self, Ending, Finished, Guard};
use super::{Shell, env};
use crate::blocking::blocking;

/// 人打的命令等多久（施工 TO-1）：一直等，到人打断（[`Halt`]）或它自己结束。`recv_timeout` 加不上去的时长照一直等。
pub(super) const PERSON_WAIT: Duration = Duration::MAX;

impl Shell {
    /// 跑人打的 `command`，`halt` 举起来时整组杀，不限时（[`PERSON_WAIT`]）；读到的边跑边交给 `live`。
    pub(super) fn person(
        &self,
        command: PersonCommand,
        halt: Halt,
        live: PersonLive,
    ) -> PersonRunning<'_> {
        self.person_within(command, (halt, live), PERSON_WAIT)
    }

    /// 同 [`Self::person`]，到时是 `wait`：测试里换短的。
    fn person_within(
        &self,
        command: PersonCommand,
        (halt, live): (Halt, PersonLive),
        wait: Duration,
    ) -> PersonRunning<'_> {
        Box::pin(async move {
            let env = env::passed(std::env::vars_os(), false);
            let prepared = self
                .program
                .command(&command.command, &command.cwd, env, None)?;
            let begun = Instant::now();
            let live = Arc::new(Live::new(live));
            let pushing = Arc::clone(&live);
            let capture = Capture::new(false).kept_at(command.keep);
            let started = process::start(prepared, None, move |text| pushing.push(&text), capture)?;
            // 起来了就看着：这一次被丢掉时整组杀掉（核心停下、会话没了）。
            let guard = Guard::new(started.group());
            let wakes = process::Wakes::new();
            halt.on_halt(wakes.halter());
            let finished = blocking(Stop::default(), move |_| started.wait(wait, wakes)).await?;
            guard.disarm();
            live.finish();
            Ok(self.ran(finished, begun.elapsed()))
        })
    }

    /// 跑完的样子：怎么结束的、退出码或信号、照前台截过的输出和截掉几个字、用时。
    fn ran(&self, finished: Finished, took: Duration) -> PersonRun {
        let Finished { ending, output } = finished;
        let omitted = match output.shown() {
            Shown::Whole(_) | Shown::Binary { .. } => 0,
            Shown::Cut { omitted, .. } => omitted,
        };
        let text = match output.is_empty() {
            true => String::new(),
            false => self.texts.results.body(&output),
        };
        let (ended, exit, signal) = match ending {
            Ending::Exited(status) => match super::background::exit(status) {
                Exit::Code(code) => (PersonEnd::Exited, Some(code), None),
                Exit::Signal(signal) => (PersonEnd::Exited, None, Some(signal)),
            },
            Ending::TimedOut => (PersonEnd::TimedOut, None, None),
            Ending::Halted => (PersonEnd::Interrupted, None, None),
        };
        PersonRun {
            ended,
            exit,
            signal,
            text,
            omitted,
            duration_ms: u64::try_from(took.as_millis()).unwrap_or(u64::MAX),
        }
    }
}

/// 边跑边交的那一头：`\r\n` 换成 `\n`，一段以 `\r` 结尾的留到下一段再看（同后台命令，`background.rs`）。
struct Live {
    live: PersonLive,
    crlf: Mutex<Crlf>,
}

impl Live {
    fn new(live: PersonLive) -> Live {
        Live {
            live,
            crlf: Mutex::new(Crlf::default()),
        }
    }

    /// 又读到一段（已经解成字）。
    fn push(&self, text: &str) {
        let text = self.lock().push(text);
        self.live.push(&text);
    }

    /// 跑完了：留着的 `\r` 交出去。
    fn finish(&self) {
        let rest = self.lock().finish();
        self.live.push(&rest);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Crlf> {
        self.crlf.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests;
