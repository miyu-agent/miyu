//! 新版的头接管旧核心（施工 HO-1，`internal/blueprint/core.md` 第 10 条、`ipc.md`「接管」；2026-11-30 项目主人定 D-1：直接
//! 打断、重启）。
//!
//! 升级以后磁盘上是新程序，旧核心却还开着；协议 1 只加不改，新头连旧核心照样握得上手，旧核心就一直被用下去。所以连核心以前
//! 先看一眼（[`older_away`]）：
//!
//! 1. 照 `run/version` 看在跑的核心是哪一版（`miyu_ipc::published`）：比自己新、一样的什么都不做，常走的路只多读一个小文件；
//! 2. 读不到（这一版以前的核心不写）、读不懂、比自己旧的，拿着拉起锁另开一条连接握手，照回应的 `core.version` 确认；
//! 3. 确实比自己旧，发 `core.stop {"handover": true}`，等它走，拉起磁盘上的自己（`miyu_ipc::hand_over`）。旧核心正在跑的回合
//!    不等，照停核心的老规矩记成「重启了」。
//!
//! 只做「新换旧」：比自己新的不动（降级以后旧头连新核心，照旧能用），同版不动。一次最多换 [`TIMES`] 次：另一份安装里旧版的头
//! 又把旧核心拉回来的，不来回打架。
//!
//! 命令行的命令连核心都先过这里（`startup::connect_or_start`）；包加的子命令转交以前也过（[`before_forward`]，只接管、不拉起：
//! 没在跑的照旧由包自己的程序去连）。`miyu core status`、`core stop`、`upgrade`、`rescue` 不过：前两个只看、只停，后两个不连核心。

use std::cmp::Ordering;
use std::io::Write;
use std::process::Command;

use serde_json::json;

use miyu_ipc::{Patience, Published, Slow, StartError};
use miyu_store::root::DataRoot;

use crate::language::{self, Language};
use crate::rpc::Rpc;
use crate::upgrade::Version;

/// 一次连核心最多换几次旧核心。
const TIMES: usize = 2;

/// 在跑的核心比自己旧，就叫它退下、拉起磁盘上的自己（`start` 是拉起核心的命令）；没在跑、不旧、认不出版本的什么都不做。
/// 慢了（等拉起锁、等新核心说好了）叫一次 `slow`。
///
/// # Errors
///
/// 旧核心 60 秒内没走；新核心起不来；别的头拿着拉起锁太久；读写出错（同 `miyu_ipc::hand_over`）。
pub(crate) async fn older_away(
    root: &DataRoot,
    start: &impl Fn() -> Command,
    slow: Slow<'_>,
) -> Result<(), StartError> {
    for _ in 0..TIMES {
        if !maybe_older(&miyu_ipc::published(root)) {
            return Ok(());
        }
        if !miyu_ipc::hand_over(root, || retire_if_older(root), start, slow).await? {
            return Ok(());
        }
    }
    Ok(())
}

/// 包加的子命令转交以前（施工 HO-1）：在跑的核心比自己旧的换掉，`miyu web`、托盘的「打开网页」也用上新核心。没在跑的不拉起。
/// 换不成的照界面语言 `language` 在 `err` 上说一句警告，照旧转交：包的程序自己连得上在跑的那一个。
pub(crate) fn before_forward(
    root: &DataRoot,
    start: &impl Fn() -> Command,
    language: Language,
    err: &mut dyn Write,
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let slow = move || crate::startup::notice(language, crate::startup::Slow::Starting);
    let result = match runtime {
        Ok(runtime) => runtime.block_on(older_away(root, start, &slow)),
        Err(error) => Err(StartError::Io(error)),
    };
    if let Err(error) = result {
        let problem = crate::diagnostic::Problem::new(crate::startup::spoken(&error));
        crate::diagnostic::warning(err, language, &problem);
    }
}

/// 照 `run/` 里记下的看，在跑的核心可能比自己旧：没有 `run/socket` 的没在跑；`run/version` 写的不比自己旧的不用看；没写、
/// 读不懂的要握手才知道。
fn maybe_older(published: &Published) -> bool {
    match published {
        Published::Nothing => false,
        Published::Version(version) => {
            !matches!(compared(version), Some(Ordering::Equal | Ordering::Greater))
        }
        Published::Unknown => true,
    }
}

/// 核心的版本 `version` 和自己的比：读不懂的没有。
fn compared(version: &str) -> Option<Ordering> {
    let own = Version::parse(env!("CARGO_PKG_VERSION"))?;
    Some(Version::parse(version)?.cmp(&own))
}

/// 拿着拉起锁再看一次（`miyu_ipc::hand_over` 的 `retire`）：连上、握手，核心报的版本确实比自己旧，发
/// `core.stop {"handover": true}`，交回真。连不上、握不了手（被拒、等过了上限）、不旧、读不懂版本、明说拒绝的交回假：不换。
/// 发了以后连接断了、没等到回应的当它接了（同 `miyu core stop`：它收到就停，回应不一定送得到）。
///
/// 握手不出声、不经 `link::hello`：出了问题照常往下连，由那一边说；这一段要能在 `miyu acp` 的多线程运行时里跑，不拿标准错误。
async fn retire_if_older(root: &DataRoot) -> bool {
    let Ok((connection, token)) = miyu_ipc::connect(root).await else {
        return false;
    };
    let mut rpc = Rpc::new(connection, "takeover");
    let hello = json!({
        "protocol": [1, 1],
        "head": {"kind": "cli", "version": env!("CARGO_PKG_VERSION")},
        "locale": language::current().locale(),
        "caps": {"input": false},
        "token": token,
    });
    let asked = rpc.call("hello", hello);
    let quiet = || {};
    let Some(Ok(Some(reply))) = miyu_ipc::patiently(asked, Patience::current(), &quiet).await
    else {
        return false;
    };
    let reported = reply["result"]["core"]["version"]
        .as_str()
        .unwrap_or_default();
    if compared(reported) != Some(Ordering::Less) {
        return false;
    }
    match rpc.call("core.stop", json!({"handover": true})).await {
        Ok(Some(reply)) => reply.get("error").is_none(),
        Ok(None) => true,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests;
