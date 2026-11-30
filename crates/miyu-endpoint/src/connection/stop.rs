//! `core.stop`：头叫核心停下（施工 DT-4 下，`internal/blueprint/protocol.md`「core.stop」）。同 `account.setup_code`，只给出示
//! 本机令牌的连接，设备令牌、密码、交接票连上的回 `local_only`；远程的在前面就挡了。
//!
//! 两种停（施工 HO-1）：人叫停的（`miyu core stop`、头上的「停止」）回应以前留下「人停的」记号（施工 CS-5），别的头断线以后自己
//! 重连见到它不再拉起；新版的头来接管的（参数 `{"handover": true}`）不留，别的头照常重连、拉起磁盘上的新程序。

use serde_json::Value;

use crate::Core;
use crate::activity::Stop;
use crate::login::Via;
use crate::refusal::Refusal;

/// 办一条 `core.stop`：交回为什么停，回应写出去以后照它叫停（[`crate::Activity`]）。人叫停的这里就留下记号：写不进的照停，
/// 只是会被别的头拉起。
pub(super) fn asked(core: &Core, via: Option<&Via>, params: &Value) -> Result<Stop, Refusal> {
    if !matches!(via.unwrap_or(&Via::Token), Via::Token) {
        return Err(Refusal::LOCAL_ONLY);
    }
    if params["handover"] == Value::Bool(true) {
        return Ok(Stop::Handover);
    }
    if let Err(error) = miyu_ipc::mark_stopped(&core.root) {
        tracing::warn!(target: "miyu::endpoint", error = %error, "stop mark not written");
    }
    Ok(Stop::Asked)
}
