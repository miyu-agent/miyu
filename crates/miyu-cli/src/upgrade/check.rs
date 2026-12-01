//! `miyu upgrade --check`（施工 UP-6，打包施工单 v2 第三节「命令行」）：只看不升。读发行版订阅，说有没有比现在新的、谁装的、
//! 能不能自己升、要人敲哪条命令。托盘的「检查更新」照 `--format json` 的那一行办（托盘 AP-26）。不验签名、不看公钥：真升的时候
//! 照常验。
//!
//! JSON 一行：`{"current","latest","channel","self","command"}`。`latest` 是比现在新的最新一版，没有的是 `null`；`channel` 是安装
//! 标记写的，没有标记的是 `null`；`self` 是 `miyu upgrade` 能不能自己升；`command` 是要人敲的命令，没有标记的是 `null`。

use serde_json::json;

use super::flow::World;
use super::found;
use super::marker::Channel;
use super::{Said, Upgrade};
use crate::Format;

/// 看的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checked {
    /// 现在这一版。
    pub(crate) current: String,
    /// 比现在新的最新一版；没有的没有。
    pub(crate) latest: Option<String>,
    /// 谁装的；没有标记的没有。
    pub(crate) channel: Option<Channel>,
    /// 要人敲的命令：没有标记的没有。
    pub(crate) command: Option<&'static str>,
    /// 印成 JSON。
    pub(crate) json: bool,
}

impl Checked {
    /// `miyu upgrade` 能不能自己升：安装脚本的、系统包的能；包管理器的、没有标记的不能。
    pub(crate) fn upgrades_itself(&self) -> bool {
        self.channel.is_some_and(Channel::upgrades_itself)
    }

    /// JSON 的那一行（不带换行）。
    pub(crate) fn json_line(&self) -> String {
        json!({
            "current": self.current,
            "latest": self.latest,
            "channel": self.channel.map(Channel::as_str),
            "self": self.upgrades_itself(),
            "command": self.command,
        })
        .to_string()
    }
}

/// 看一次：订阅里一个能算的发布都没有的（还没有正式版、一个都没有）也当没有新版。
pub(crate) fn run(args: &Upgrade, world: &World<'_>, channel: Option<Channel>) -> Said {
    let latest = match found::newest(args, world) {
        Ok(latest) => latest.map(|release| release.version.to_string()),
        Err(Said::OnlyPre | Said::NoRelease) => None,
        Err(said) => return said,
    };
    Said::Checked(Checked {
        current: world.current.to_string(),
        latest,
        channel,
        command: channel.map(|channel| channel.command(&|path| world.host.has(path))),
        json: args.format == Format::Json,
    })
}
