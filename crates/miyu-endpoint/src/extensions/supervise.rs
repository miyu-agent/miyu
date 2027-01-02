//! 看管一个扩展（施工 9-4 上，`internal/blueprint/extensions.md`「怎么走」第 1、2、4、5 条）：拉起，把标准输入输出交给协议的连接，
//! 等它退出，照退出的样子退避再拉起，或者停下。请它退出就是关它的标准输入；等一会儿没退的杀掉。

#[cfg(test)]
mod tests;

use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Weak;
use std::time::Duration;

use tokio::process::{Child, Command};
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

use miyu_sandbox::lifeline::Kept;

use super::{Reason, Shared, State, TARGET, idle::UseWatch, stderr};
use crate::Core;
use crate::connection::serve_spawned;

/// 连续失败几次停下。
pub(super) const TRIES: u32 = 5;

/// 程序正被别的进程开着写（Linux 回「Text file busy」）时，拉起最多试几次、每次隔多久（施工 F-8 上再补）：包带的程序是装的
/// 时候拷进来的，拷的那一刻核心正好起别的子进程的话，子进程在换成自己的程序以前也攥着写它的句柄。一会儿就放开，等等就好。
const BUSY_TRIES: u32 = 20;
const BUSY_WAIT: Duration = Duration::from_millis(50);

/// Windows 上不弹控制台窗口：核心多半是没有控制台的后台进程，起控制台程序会新开一个窗口。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 等多久、退避多久。出厂的见 [`Timing::default`]；测试里设短的，不用真等。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// 请它退出以后等多久再杀。
    pub grace: Duration,
    /// 握了手、连着跑满多久，下一次失败从 1 数。
    pub stable: Duration,
    /// 第一次退避多久，之后每次翻倍。
    pub backoff: Duration,
    /// 退避最多多久。
    pub longest: Duration,
    /// 回合开始问扩展要加的字（`user.append`），每一个最多等多久：过了的当没交。
    pub answer: Duration,
}

impl Default for Timing {
    /// 等 5 秒再杀，跑满 60 秒算稳了，退避从 1 秒起、最多 60 秒；回合开始的问话等 300 毫秒（人在等这一轮开始）。
    fn default() -> Timing {
        Timing {
            grace: Duration::from_secs(5),
            stable: Duration::from_secs(60),
            backoff: Duration::from_secs(1),
            longest: Duration::from_secs(60),
            answer: Duration::from_millis(300),
        }
    }
}

/// 怎么拉起一个包。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plan {
    /// 运行日志里写的：包的编号（[`super::Instance::label`]）。
    pub(super) id: String,
    /// 纯工具扩展的空闲时限（施工 LL-2）。
    pub(super) idle: Option<Duration>,
    /// 哪一份（施工 IM-1 中）：连进来时照它认是谁。
    pub(super) instance: super::Instance,
    /// 怎么起程序：包的 `bin/` 里的、`miyu` 旁边的，Windows 上照 `#!` 起的是解释器加脚本（施工 X-34）。
    pub(super) launch: miyu_store::packages::Launch,
    /// 参数：清单的 `[process] args`。
    pub(super) args: Vec<String>,
    /// 核心手上的数据根：拉起时设成 `MIYU_HOME`（施工 O-18，`extensions.md`「怎么走」第 1 条）。
    pub(super) home: PathBuf,
    /// 核心手上的资源目录：拉起时设成 `MIYU_RESOURCES`（施工 O-18）。
    pub(super) resources: PathBuf,
    /// 这个包的文件夹（清单所在的那一层，出厂的在资源目录、自己装的在数据根的 `packages/`）：拉起时设成 `MIYU_PACKAGE_DIR`（施工 S-6 上，
    /// `extensions.md`「怎么走」第 1 条）。
    pub(super) package: PathBuf,
    /// 标准错误接到哪个文件。
    pub(super) log: PathBuf,
}

/// 退出了一次以后怎么办。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Next {
    /// 过 `after` 再拉起；连续失败了 `failures` 次。
    Retry { failures: u32, after: Duration },
    /// 停下；连续失败了 `failures` 次。
    Stop { reason: Reason, failures: u32 },
}

/// 已经连续失败了 `failures` 次，这次退出码是 `code`（被信号杀掉、等不到的没有），`stable` 是握了手、连着跑满了：退出码 1
/// 停下；跑满了的这一次从 1 数，不然加一；到了 [`TRIES`] 停下，没到的退避。
pub(super) fn next(timing: &Timing, failures: u32, code: Option<i32>, stable: bool) -> Next {
    let failures = if stable { 1 } else { failures + 1 };
    if code == Some(1) {
        return Next::Stop {
            reason: Reason::ConfigError,
            failures,
        };
    }
    if failures >= TRIES {
        return Next::Stop {
            reason: Reason::FailedRepeatedly,
            failures,
        };
    }
    Next::Retry {
        failures,
        after: backoff(timing, failures),
    }
}

/// 第 `failures` 次失败以后退避多久：第一次 `backoff`，之后每次翻倍，最多 `longest`。
pub(crate) fn backoff(timing: &Timing, failures: u32) -> Duration {
    let doubled = timing
        .backoff
        .saturating_mul(1 << failures.saturating_sub(1).min(16));
    doubled.min(timing.longest)
}

/// 看管包 `plan.id`，直到停下，或者 `asked` 来了（请它退出、等它退出以后交回，状态由叫停的一方记）。核心没了的也交回。
pub(super) async fn run(
    core: Weak<Core>,
    plan: Plan,
    shared: Shared,
    mut asked: watch::Receiver<bool>,
    timing: Timing,
    mut usage: Option<UseWatch>,
) {
    let id = plan.id.as_str();
    let mut failures = 0;
    loop {
        if shared.get().state == State::Dormant
            && let Some(usage) = &mut usage
        {
            tokio::select! {
                biased;
                _ = asked.changed() => return,
                () = usage.until_woken() => {}
            }
            set(&shared, State::Starting { pid: None }, 0);
            usage.reopen();
        }
        let Some(owner) = core.upgrade() else {
            return;
        };
        // 共用的组拿到这一次退出、收掉以后才丢（施工 XH-1、LW-28）：核心没了，组里看门的杀整组。
        let (mut child, _kept, mut pump) = match spawn_settled(&plan).await {
            Ok(spawned) => spawned,
            Err(error) => {
                tracing::warn!(target: TARGET, package = id, error = %error, "extension not started");
                // 起不来的原话写进它的标准错误（施工 X-34）：停下的带最后几行照它说，例如 Windows 上解释器没装。
                noted(&plan, &error);
                set(&shared, State::Stopped(Reason::CannotStart), failures);
                return;
            }
        };
        let pid = child.id().unwrap_or_default();
        tracing::info!(target: TARGET, package = id, pid, "extension started");
        set(&shared, State::Starting { pid: Some(pid) }, failures);
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            // 两头都接了管道，不会没有。
            set(&shared, State::Stopped(Reason::CannotStart), failures);
            return;
        };
        let (ready, shook) = oneshot::channel();
        let serving = serve_spawned(
            tokio::io::join(output, input),
            owner,
            ready,
            plan.instance.clone(),
        );
        let watched = Watched {
            shared: &shared,
            id,
            pid,
            failures,
        };
        let (exit, ready_at) = watched
            .serve(serving, shook, &mut asked, usage.as_mut().zip(plan.idle))
            .await;
        let (status, killed) = finish(&mut child, timing.grace).await;
        // 标准错误读完了再记状态：停下的带最后几行照文件给（施工 AUD-8）。
        pump.drained().await;
        let code = exit_code(
            status.as_ref().and_then(std::process::ExitStatus::code),
            killed,
        );
        let said = status.map_or_else(|| "unknown".to_string(), |status| status.to_string());
        if exit != Exit::Lost {
            tracing::info!(target: TARGET, package = id, status = said.as_str(), "extension exited");
            if exit == Exit::Idle {
                failures = 0;
                set(&shared, State::Dormant, 0);
                continue;
            }
            return;
        }
        tracing::warn!(target: TARGET, package = id, status = said.as_str(), "extension exited");
        let stable = ready_at.is_some_and(|at| at.elapsed() >= timing.stable);
        match next(&timing, failures, code, stable) {
            Next::Stop { reason, failures } => {
                tracing::warn!(target: TARGET, package = id, reason = reason.as_str(), failures, "extension stopped");
                set(&shared, State::Stopped(reason), failures);
                return;
            }
            Next::Retry {
                failures: now,
                after,
            } => {
                failures = now;
                tracing::info!(target: TARGET, package = id, failures, after_ms = after.as_millis(), "extension waiting");
                set(
                    &shared,
                    State::Waiting {
                        until: Instant::now() + after,
                    },
                    failures,
                );
                tokio::select! {
                    () = tokio::time::sleep(after) => {}
                    _ = asked.changed() => return,
                }
            }
        }
    }
}

#[derive(PartialEq, Eq)]
enum Exit {
    Lost,
    Requested,
    Idle,
}

/// 一次拉起，连着的这一段。
struct Watched<'a> {
    shared: &'a Shared,
    id: &'a str,
    pid: u32,
    failures: u32,
}

impl Watched<'_> {
    /// 等连接断了、请它退出或空闲到点。握成了记成在跑。交回退出原因和握成的时间。交回时连接已经丢下了：它的标准输入
    /// 关了。
    async fn serve(
        &self,
        serving: impl Future<Output = ()>,
        mut shook: oneshot::Receiver<()>,
        asked: &mut watch::Receiver<bool>,
        mut idle: Option<(&mut UseWatch, Duration)>,
    ) -> (Exit, Option<Instant>) {
        tokio::pin!(serving);
        let mut ready_at = None;
        let mut listening = true;
        loop {
            tokio::select! {
                () = &mut serving => return (Exit::Lost, ready_at),
                done = &mut shook, if listening => {
                    listening = false;
                    if done.is_ok() {
                        ready_at = Some(Instant::now());
                        tracing::info!(target: TARGET, package = self.id, pid = self.pid, "extension ready");
                        set(self.shared, State::Running { pid: Some(self.pid) }, self.failures);
                    }
                }
                _ = asked.changed() => return (Exit::Requested, ready_at),
                () = wait_idle(ready_at, &mut idle), if ready_at.is_some() && idle.is_some() => {
                    return (Exit::Idle, ready_at);
                }
            }
        }
    }
}

/// 未握手或没设时限时保持原来的常驻行为。
async fn wait_idle(ready_at: Option<Instant>, idle: &mut Option<(&mut UseWatch, Duration)>) {
    if let (Some(since), Some((uses, timeout))) = (ready_at, idle) {
        uses.until_idle(since, *timeout).await;
    }
}

/// 起不来：往这个包的标准错误文件里写一行哪个程序、为什么。写不进去的不管。
fn noted(plan: &Plan, error: &io::Error) {
    use miyu_log::Sink as _;
    if let Ok(file) = stderr::open(&plan.log) {
        file.write_line(&format!(
            "cannot start {}: {error}",
            plan.launch.program.display()
        ));
    }
}

/// 拉起（[`spawn`]）；程序正被开着写的等 [`BUSY_WAIT`] 再试，最多 [`BUSY_TRIES`] 次。别的错误照旧交回。
async fn spawn_settled(plan: &Plan) -> io::Result<(Child, Kept, stderr::Pump)> {
    let mut tries = 1;
    loop {
        match spawn(plan) {
            Err(error)
                if error.kind() == io::ErrorKind::ExecutableFileBusy && tries < BUSY_TRIES =>
            {
                tries += 1;
                tokio::time::sleep(BUSY_WAIT).await;
            }
            done => return done,
        }
    }
}

/// 拉起：先清掉它上一回的短命暂存、建好给它的几处（设计 55 第四节，[`miyu_store::program::PackageDirs::ready`]，只在数据根
/// 里建），标准错误接管道、一行行写进它的文件（[`stderr::pump`]，满了轮换），核心丢下它时杀掉。核心没了它跟着走（施工 XH-1，[`miyu_sandbox::lifeline::keep`]）：Unix 上
/// 起在长住的子进程共用的那个组里、组里有看门的（施工 LW-28），Windows 上在核心的作业对象里；看门的起不来的记一行 `WARN`，照旧拉起。
fn spawn(plan: &Plan) -> io::Result<(Child, Kept, stderr::Pump)> {
    use miyu_store::program;
    let root = miyu_store::root::DataRoot::at(plan.home.clone());
    let dirs = program::PackageDirs::ready(&root, &plan.instance.package, plan.package.clone())?;
    let log = stderr::open(&plan.log)?;
    let mut command = plan.launch.command();
    // 环境照核心的，数据根、资源目录设成核心手上的（施工 O-18）：扩展和核心认同一份，不管核心是怎么找到它们的；主程序的真实位置
    // （施工 G-15）：核心就是 `miyu core`，扩展要拉起核心、跑 `miyu` 的子命令照它找；包文件夹由核心挑是哪一层，扩展照它读自己的
    // 文件，不自己拼数据根的布局（施工 S-6 上）；它在各层的那一格照设计 55 第四节的名字给，交真实位置，工作目录照旧是状态目录
    // （施工 F-15）。和 `miyu <包的命令>` 同一份（`PackageDirs::launch_env`，施工 VS-1）。
    command
        .args(&plan.args)
        .envs(dirs.launch_env(&plan.home, &plan.resources))
        .current_dir(&dirs.state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let kept = miyu_sandbox::lifeline::keep(&mut command).unwrap_or_else(|error| {
        tracing::warn!(target: TARGET, package = plan.id.as_str(), error = %error, "extension lifeline not started");
        Kept::default()
    });
    let mut command = Command::from(command);
    command.kill_on_drop(true);
    let mut child = command.spawn()?;
    let pump = stderr::pump(&mut child, log);
    Ok((child, kept, pump))
}

/// 连接丢下了（标准输入关了）：等它退出，最多等 `grace`，没退的杀掉。交回它怎么退出的（等不到的没有），和是不是核心杀掉的。
async fn finish(child: &mut Child, grace: Duration) -> (Option<std::process::ExitStatus>, bool) {
    if let Ok(waited) = tokio::time::timeout(grace, child.wait()).await {
        return (waited.ok(), false);
    }
    if let Err(error) = child.start_kill() {
        tracing::warn!(target: TARGET, error = %error, "extension not killed");
    }
    (child.wait().await.ok(), true)
}

/// 照退出码判下一步用的退出码：核心杀掉的当没有退出码（施工 9-4 修）。Windows 上杀掉的进程退出码是 1，不当它说「配置错」，
/// 照一次失败退避重启；Unix 上杀掉的本来就是被信号杀掉，没有退出码。
pub(super) fn exit_code(code: Option<i32>, killed: bool) -> Option<i32> {
    if killed { None } else { code }
}

/// 记下状态，广播一声。
fn set(shared: &Shared, state: State, failures: u32) {
    shared.set(state, failures);
}
