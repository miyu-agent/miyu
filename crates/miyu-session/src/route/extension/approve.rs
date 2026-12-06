//! 扩展驱动在一次调用进行中要人确认（施工 ACP-8，蓝图 `session/driver-ask.md`），执行器这一头：主请求的交给会话问人
//! （[`Asker`]，经 actor 的收件箱），辅助请求、试一家这类没有会话的当场拒。

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use miyu_kernel::id::Seq;
use miyu_models::provider::DriverRef;

use super::super::driver_port::DriverAsk;
use crate::driver_ask::refused;
use crate::port::Back;

/// 主请求 `seen` 问人走哪一路：送回这个会话的 actor。辅助请求没有（[`crate::Reports::asker`]）。
#[derive(Debug, Clone)]
pub(crate) struct Asker {
    pub(crate) seen: Seq,
    pub(crate) back: mpsc::UnboundedSender<Back>,
}

/// 交给 actor 的答的那一头：放掉了没答的，端口回「没了」。
#[derive(Debug)]
pub(crate) struct Answerer {
    reply: Option<oneshot::Sender<Result<Value, String>>>,
}

impl Answerer {
    /// 答：回驱动的 `result`，或者参数写得不对的原因。
    #[expect(
        clippy::let_underscore_must_use,
        reason = "端口那一头不等了：驱动这一次已经没了，回的话没人要"
    )]
    pub(crate) fn answer(mut self, answer: Result<Value, String>) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(answer);
        }
    }
}

/// 这一次调用要人确认时问谁。
pub(super) struct Asking {
    asker: Option<Asker>,
    driver: DriverRef,
}

impl Asking {
    /// 驱动 `driver` 的这一次，问人走 `asker`（没有的当场拒）。
    pub(super) fn new(asker: Option<Asker>, driver: DriverRef) -> Asking {
        Asking { asker, driver }
    }

    /// 驱动要人确认：主请求的交给 actor；没有会话的当场拒。actor 不在了的放掉，端口回「没了」。
    #[expect(
        clippy::let_underscore_must_use,
        reason = "端口那一头不等了：驱动这一次已经没了"
    )]
    pub(super) fn ask(&self, ask: DriverAsk) {
        let DriverAsk { params, reply } = ask;
        let Some(asker) = &self.asker else {
            let _ = reply.send(refused(&params));
            return;
        };
        let answerer = Answerer { reply: Some(reply) };
        let back = Back::DriverAsk {
            seen: asker.seen,
            driver: self.driver.clone(),
            params,
            reply: answerer,
        };
        let _ = asker.back.send(back);
    }
}
