//! 有没有人在用：连着几个连接（施工 3-9 上，[`Connected`]），和「来请求了、连上了、断开了」的信号（施工 V-5 中、V-6 下，
//! [`Activity`]）；头叫核心停下的信号也在这里（施工 DT-4 下，`core.stop`），核心的进程照它停。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use tokio::sync::watch;

use crate::Core;

/// 头为什么叫核心停下（`core.stop`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// 人叫停的（施工 DT-4 下）：`miyu core stop`、头上的「停止」，留下「人停的」记号（施工 CS-5）。
    Asked,
    /// 新版的头来接管（施工 HO-1，参数 `{"handover": true}`）：不留记号，别的头断线以后照常重连、拉起磁盘上的新程序。
    Handover,
}

/// 来请求了、连上了、断开了：连接每读到一个请求叫一声（`connection.rs`），连上、断开各叫一声（`Connected`，施工 V-6
/// 下）。核心照它在一阵请求过去、安静下来以后把堆里空着的还给系统（`miyu-core` 的 `settle.rs`），照它算空闲退出（`serve.rs`）：
/// 只在有动静时叫醒等着的，平时谁都不醒。是个计数：几处各拿一份 [`Activity::subscribe`]，各自都叫得醒。
#[derive(Debug)]
pub struct Activity {
    /// 叫了几声。
    touched: watch::Sender<u64>,
    /// 有没有头叫停、为什么（施工 DT-4 下、HO-1）：只会从没有变成有。
    stop: watch::Sender<Option<Stop>>,
}

impl Default for Activity {
    fn default() -> Activity {
        Activity {
            touched: watch::Sender::new(0),
            stop: watch::Sender::new(None),
        }
    }
}

impl Activity {
    /// 叫一声：计数加一，各处等着的都醒。
    pub fn touch(&self) {
        self.touched
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    /// 拿一份来等：`changed()` 等下一声；拿到以前叫过的不算。
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.touched.subscribe()
    }

    /// 头叫核心停下（`core.stop`，施工 DT-4 下）：回应写出去以后才叫，叫过的再叫不变（先到的原因算数）。
    pub(crate) fn ask_to_stop(&self, why: Stop) {
        self.stop.send_if_modified(|stop| {
            let first = stop.is_none();
            stop.get_or_insert(why);
            first
        });
    }

    /// 等到有头叫停，交回为什么：叫过了的马上交回，没叫的一直等（`miyu-core` 的 `serve.rs` 照它停，原因是 `request` 或
    /// `handover`）。
    pub async fn stop_requested(&self) -> Stop {
        let mut asked = self.stop.subscribe();
        // 发的一头就在 `self` 里，等的时候断不了；真断了也当没人叫停。
        // 读出来就放下 `Ref`：它不能跨着等。
        let why = asked
            .wait_for(Option::is_some)
            .await
            .ok()
            .and_then(|why| *why);
        match why {
            Some(why) => why,
            None => std::future::pending().await,
        }
    }
}

/// 连着的一个连接：数着，走的时候减掉，连接的任务被叫停了也减。
pub(crate) struct Connected(Arc<Core>);

impl Connected {
    /// 数上一个。
    pub(crate) fn new(core: Arc<Core>) -> Connected {
        core.connections.fetch_add(1, Ordering::AcqRel);
        core.activity.touch();
        Connected(core)
    }
}

/// 走的时候减掉，再叫一声（施工 V-6 下）：空闲退出照它重新算，不隔一阵再看。
impl Drop for Connected {
    fn drop(&mut self) {
        self.0.connections.fetch_sub(1, Ordering::AcqRel);
        self.0.activity.touch();
    }
}
