//! `shell.output`（施工 BG-1，`internal/blueprint/protocol.md` 的 `shell.output`）：人用 `!` 打的一条命令还在跑时，头读它到这时
//! 为止的输出，边跑边刷新，不用等 `shell.ran`。参数、读法、回应的样子都和 `job.output` 一样（[`job_output::serve`]），只是
//! 认的是那句 `message.user` 的序号，读的是会话边跑边写的那一份（`Handle::shell_output`）。
//!
//! 还排着没跑的照样认：在跑、没有输出。跑完了、`shell.ran` 记下了，会话删掉那一份，这里答 `unknown_shell`，头照 `shell.ran`
//! 显示。

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;

use miyu_kernel::id::{Seq, SessionId};
use miyu_session::Handle;
use miyu_tool::Output;

use crate::Core;
use crate::job_output::{self, written};
use crate::refusal::Refusal;

/// `shell.output` 的参数。
#[derive(Debug, Deserialize)]
pub(crate) struct Params {
    session: String,
    /// 写了 `shell` 的那句 `message.user` 的序号。
    message: u64,
    /// 同 `job.output`。
    #[serde(default, deserialize_with = "written")]
    tail: Option<u64>,
    /// 同 `job.output`。
    #[serde(default, deserialize_with = "written")]
    after: Option<u64>,
    /// 同 `job.output`：带 `after` 的，没有新的、命令还没跑完就等到有、或者跑完了再答；还排着的等到它开始跑。
    #[serde(default)]
    wait: bool,
}

/// 读 `params` 说的那一句命令跑着时的输出，交回回应的 `result`。参数先查，不对的不找会话。
pub(crate) async fn read(core: &Arc<Core>, params: Params) -> Result<Value, Refusal> {
    let mode = job_output::mode(params.tail, params.after, params.wait)?;
    let session = SessionId::parse(&params.session).map_err(|_| Refusal::BAD_PARAMS)?;
    let message = Seq::new(params.message).ok_or(Refusal::BAD_PARAMS)?;
    let found = core.sessions.get(core, &session).await?;
    let handle = &found.handle;
    job_output::serve(handle, mode, || {
        output_of(core, (&session, handle), message)
    })
    .await
}

/// 读这一句这时的样子：不是还没记下 `shell.ran` 的命令的 `unknown_shell`；会话停了的从表里拿掉，`stopped`。
async fn output_of(
    core: &Core,
    (session, handle): (&SessionId, &Handle),
    message: Seq,
) -> Result<Output, Refusal> {
    match handle.shell_output(message).await {
        Ok(Some(output)) => Ok(output),
        Ok(None) => Err(Refusal::UNKNOWN_SHELL),
        Err(_) => {
            core.sessions.forget(session).await;
            Err(Refusal::STOPPED)
        }
    }
}
