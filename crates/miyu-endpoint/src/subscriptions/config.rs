//! 配置的订阅（`internal/blueprint/config.md`「协议」「订阅配置的推送」，施工 8-4）：一个连接至多一个，一个转发任务。它读配置
//! 服务的推送，照这个连接这一刻的语言写成 `config.changed` 放进连接的写队列；读得慢、掉了队，推一条 `resync`
//! （`{"stream":"config"}`），这个订阅就停了，头重新订阅、`config.get` 补上。
//!
//! `config.set` 的回应也交给它（照会话的订阅那样，`subscriptions.rs`）：配置服务先推、后回应，回应到手时这一次的推送一定
//! 已经在它的队列里了；先把已经到了的推送放进写队列，再放回应，发 `config.set` 的那个连接先见推送、后见回应。停了以后
//! 接着转回应，直到连接不要它了。
//!
//! 供应商的模型列表变了也从这里推（施工 V-26，`models.md` 第二条第 10 条）：`models.changed`，带哪几家，不带条目，头照自己的
//! 参数重取 `model.list`。读得慢漏掉的不补：头初次连上、`resync` 以后本来就整份重读。
//!
//! 运行状态行的词变了也从这里推（施工 RW-1，`status_words/push.rs`）：推完 `config.changed`、收到「哪个包变了」（装卸、开关）
//! 时照这一刻再算一次，变了推 `status.words.changed`。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::broadcast::{self, error::RecvError, error::TryRecvError};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use miyu_store::human::Human;

use crate::Core;
use crate::config::push::Changed;
use crate::hello::language_of;
use crate::status_words::push::Pushed;

/// 配置的订阅的转发任务。
#[derive(Debug)]
pub(super) struct ConfigForwarder {
    /// 交回应给它的那一头。
    replies: mpsc::UnboundedSender<String>,
    /// 还在不在推。
    pushing: Arc<AtomicBool>,
    /// 转发任务：连接断了跟着停。
    task: JoinHandle<()>,
}

impl ConfigForwarder {
    /// 起一个：从 `pushes` 读，照 `system`（`ui.language` 是 `auto` 时用的那一种）和推送带着的配置定语言，写进 `out`。
    pub(super) fn start(
        core: Arc<Core>,
        pushes: broadcast::Receiver<Arc<Changed>>,
        system: &'static str,
        out: mpsc::Sender<String>,
    ) -> ConfigForwarder {
        let (replies, waiting) = mpsc::unbounded_channel();
        let pushing = Arc::new(AtomicBool::new(true));
        let lists = core.model_data.list_changes();
        let packages = (
            core.package_changes.subscribe(),
            core.extensions.subscribe(),
        );
        let words = Pushed::start(&core, &core.config_now().borrow(), system);
        let task = tokio::spawn(forward(
            Writer { core, system, out },
            Receivers {
                pushes,
                lists,
                packages,
                words,
            },
            waiting,
            Arc::clone(&pushing),
        ));
        ConfigForwarder {
            replies,
            pushing,
            task,
        }
    }

    /// 还在推：掉了队的不算，头重新订阅，换一个新的。
    pub(super) fn pushing(&self) -> bool {
        self.pushing.load(Ordering::Acquire)
    }

    /// 连接断了：转发任务跟着停。取消订阅、换一个新的不叫它：丢掉这一个，交回应的那一头跟着没了，它把已经交给它的回应
    /// 放完再退。
    pub(super) fn abort(&self) {
        self.task.abort();
    }

    /// 交一条回应给它；它已经不收了的，交回这一行。
    pub(super) fn reply(&self, line: String) -> Result<(), String> {
        self.replies
            .send(line)
            .map_err(|mpsc::error::SendError(line)| line)
    }
}

/// 转发任务收的几头：配置的推送、模型列表变了、哪个包变了（装卸、开关），和上一次推的运行状态行的词。
struct Receivers {
    pushes: broadcast::Receiver<Arc<Changed>>,
    lists: broadcast::Receiver<Vec<String>>,
    packages: (broadcast::Receiver<String>, broadcast::Receiver<String>),
    words: Pushed,
}

/// 往写队列里写：照哪一种语言、写到哪。
struct Writer {
    core: Arc<Core>,
    system: &'static str,
    out: mpsc::Sender<String>,
}

impl Writer {
    /// 写一条推送：照推送带着的配置定这一刻的语言。要用的字缺了的这一条不推（已经记了 `WARN`）。写队列关了交回 `false`。
    async fn push(&self, changed: &Changed) -> bool {
        let language = language_of(&changed.config, self.system);
        let line = match Human::load(&self.core.resources, language) {
            Ok(words) => changed.line(&words),
            Err(error) => {
                tracing::warn!(target: "miyu::config", error = %error, "resource unreadable");
                return true;
            }
        };
        match line {
            Ok(line) => self.out.send(line).await.is_ok(),
            Err(_) => true,
        }
    }

    /// 照配置 `config` 再算一次运行状态行的词，变了推一条 `status.words.changed`。写队列关了交回 `false`。
    async fn words(&self, words: &mut Pushed, config: &crate::config::Config) -> bool {
        match words.next(&self.core, config, self.system) {
            Some(line) => self.out.send(line).await.is_ok(),
            None => true,
        }
    }

    /// 几家供应商的模型列表变了（施工 V-26）：推一条 `models.changed`。写队列关了交回 `false`。
    async fn lists_changed(&self, providers: &[String]) -> bool {
        let line = serde_json::json!({"jsonrpc": "2.0", "method": "models.changed",
            "params": {"providers": providers}});
        self.out.send(line.to_string()).await.is_ok()
    }

    /// 掉了队：推一条 `resync`。
    async fn resync(&self) -> bool {
        tracing::warn!(target: "miyu::endpoint", stream = "config", "lagged, resync");
        let line = r#"{"jsonrpc":"2.0","method":"resync","params":{"stream":"config"}}"#;
        self.out.send(line.to_string()).await.is_ok()
    }
}

/// 转发：先转推送和回应；推送停了（掉了队），接着转回应，直到连接不要它了。
async fn forward(
    writer: Writer,
    mut receivers: Receivers,
    mut replies: mpsc::UnboundedReceiver<String>,
    pushing: Arc<AtomicBool>,
) {
    relay(&writer, &mut receivers, &mut replies).await;
    pushing.store(false, Ordering::Release);
    while let Some(reply) = replies.recv().await {
        if writer.out.send(reply).await.is_err() {
            break;
        }
    }
}

/// 转发的主循环：交回来的时候，这个订阅不再推了（掉了队、连接断了、连接不要它了）。
async fn relay(
    writer: &Writer,
    receivers: &mut Receivers,
    replies: &mut mpsc::UnboundedReceiver<String>,
) {
    let Receivers {
        pushes,
        lists,
        packages: (installed, switched),
        words,
    } = receivers;
    // 列表变了、包变了的那几头没了（核心在停）就不再听它，免得一直醒。
    let mut listening = true;
    let mut watching = [true, true];
    loop {
        tokio::select! {
            biased;
            reply = replies.recv() => {
                let Some(reply) = reply else {
                    return;
                };
                // 先放已经到了的推送；放着放着掉了队，这条回应也照样放出去再停。
                let mut alive = true;
                loop {
                    let next = match pushes.try_recv() {
                        Ok(changed) => {
                            writer.push(&changed).await && writer.words(words, &changed.config).await
                        }
                        Err(TryRecvError::Lagged(_)) => {
                            writer.resync().await;
                            false
                        }
                        Err(TryRecvError::Empty | TryRecvError::Closed) => break,
                    };
                    if !next {
                        alive = false;
                        break;
                    }
                }
                if writer.out.send(reply).await.is_err() || !alive {
                    return;
                }
            }
            changed = lists.recv(), if listening => {
                match changed {
                    Ok(providers) => {
                        if !writer.lists_changed(&providers).await {
                            return;
                        }
                    }
                    // 漏掉的不补：头 `resync`、重连以后整份重读。
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => listening = false,
                }
            }
            changed = installed.recv(), if watching[0] => {
                if !package_changed(writer, words, changed, &mut watching[0]).await {
                    return;
                }
            }
            changed = switched.recv(), if watching[1] => {
                if !package_changed(writer, words, changed, &mut watching[1]).await {
                    return;
                }
            }
            next = pushes.recv() => {
                let alive = match next {
                    Ok(changed) => {
                        writer.push(&changed).await && writer.words(words, &changed.config).await
                    }
                    Err(RecvError::Lagged(_)) => {
                        writer.resync().await;
                        false
                    }
                    // 配置服务没了：核心在停。
                    Err(RecvError::Closed) => false,
                };
                if !alive {
                    return;
                }
            }
        }
    }
}

/// 哪个包变了（装卸、开关、扩展的状态）：照这一刻的配置再算一次运行状态行的词。漏掉了几条的照样算一次（算的是这一刻的整份）；
/// 那一头没了的不再听。写队列关了交回 `false`。
async fn package_changed(
    writer: &Writer,
    words: &mut Pushed,
    changed: Result<String, RecvError>,
    watching: &mut bool,
) -> bool {
    if let Err(RecvError::Closed) = changed {
        *watching = false;
        return true;
    }
    let config = writer.core.config_now().borrow().clone();
    writer.words(words, &config).await
}
