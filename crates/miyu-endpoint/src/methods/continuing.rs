//! 人接着聊的方法（施工 ARC-2，`internal/blueprint/protocol.md`「办之前过的几道」第 5 条）：人的头对只读存档调它们，核心先把
//! 存档转成普通会话再照常办（`import::refused`）。表外的不转。每个方法配着它自己读参数的那个类型：参数读不成的请求办不成，
//! 不值得为它把存档转掉。

use super::params;
use super::params::{
    ClearParams, CompactParams, PermissionParams, RedoParams, RevertParams, SendParams,
    UnrevertParams,
};
use crate::commands::RunParams;
use crate::forking::ForkParams;
use crate::models::ConfigureParams;
use crate::schedules::methods::AddParams;
use crate::wire::Request;
use crate::workspace;

/// 参数照方法自己的类型读不读得成。
type Reads = fn(&Request) -> bool;

/// 方法和它的参数。
const CONTINUING: &[(&str, Reads)] = &[
    ("session.send", reads::<SendParams>),
    ("session.redo", reads::<RedoParams>),
    ("session.revert", reads::<RevertParams>),
    ("session.unrevert", reads::<UnrevertParams>),
    ("session.compact", reads::<CompactParams>),
    ("session.clear", reads::<ClearParams>),
    ("session.fork", reads::<ForkParams>),
    ("session.configure", reads::<ConfigureParams>),
    ("session.set_permission_level", reads::<PermissionParams>),
    ("session.set_workspace", reads::<workspace::SetParams>),
    ("command.run", reads::<RunParams>),
    ("schedule.add", reads::<AddParams>),
];

fn reads<T: serde::de::DeserializeOwned>(request: &Request) -> bool {
    params::<T>(request).is_ok()
}

/// 是接着聊的方法的话，它的参数读不读得成；不是的没有。
pub(crate) fn continuing(request: &Request) -> Option<bool> {
    CONTINUING
        .iter()
        .find(|(method, _)| *method == request.method)
        .map(|(_, reads)| reads(request))
}
