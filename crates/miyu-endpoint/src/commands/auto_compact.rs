//! `/auto-compact`（施工 AC-1，`internal/blueprint/compaction.md` 第十五条）：当前会话可以单独关闭；
//! 带 `all` 走系统配置的写入和通知，不改变会话的选择。

use std::sync::Arc;

use miyu_kernel::session::Command;

use super::{Call, Commands, Ran, Running, Said, Slash, accepted, command};
use crate::config::{self, set::SetParams};
use crate::refusal::Refusal;

pub(super) fn register(commands: &mut Commands) {
    commands.register(Arc::new(AutoCompact));
}

struct AutoCompact;

impl Slash for AutoCompact {
    fn name(&self) -> &'static str {
        "auto-compact"
    }

    fn summary(&self) -> &'static str {
        "commands/summary/auto-compact"
    }

    fn argument(&self) -> Option<&'static str> {
        Some("commands/argument/auto-compact")
    }

    fn usage(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("", "commands/usage/auto-compact/show"),
            ("off", "commands/usage/auto-compact/off"),
            ("on", "commands/usage/auto-compact/on"),
            ("off all", "commands/usage/auto-compact/off-all"),
            ("on all", "commands/usage/auto-compact/on-all"),
        ]
    }

    fn run<'a>(&'a self, call: Call<'a>) -> Running<'a> {
        Box::pin(async move {
            let mut words = call.rest.split_whitespace();
            let enabled = match words.next() {
                None => return status(&call, Vec::new()).await,
                Some("on") => true,
                Some("off") => false,
                Some(_) => return Err(Refusal::BAD_PARAMS),
            };
            match (words.next(), words.next()) {
                (None, None) => {
                    let set = Command::SetAutoCompactionDisabled { disabled: !enabled };
                    let outcome = command(
                        call.core,
                        call.session,
                        call.handle(),
                        call.id,
                        call.by,
                        set,
                    )
                    .await?;
                    status(&call, accepted(outcome)?).await
                }
                (Some("all"), None) => global(&call, enabled),
                _ => Err(Refusal::BAD_PARAMS),
            }
        })
    }
}

/// 写系统设置后让订阅设置的界面照 `config.changed` 更新；不让桥或扩展借会话命令改设置。
fn global(call: &Call<'_>, enabled: bool) -> Result<Ran, Refusal> {
    if !call.system_settings || !call.by.is_owner() {
        return Err(Refusal::OWNER_ONLY);
    }
    config::set::set(
        call.core,
        *call.peer,
        call.id,
        SetParams::switch("compaction.auto".to_string(), Some(enabled)),
    )?;
    let key = if enabled {
        "commands/auto-compact/global-on"
    } else {
        "commands/auto-compact/global-off"
    };
    Ok(Ran {
        events: Vec::new(),
        said: Said::plain(key),
    })
}

/// 说下一轮的生效状态。两处都关闭时也说清恢复全局不会打开这个会话。
async fn status(call: &Call<'_>, events: Vec<u64>) -> Result<Ran, Refusal> {
    let current = call
        .handle()
        .current()
        .await
        .map_err(|_| Refusal::STOPPED)?;
    let key = match (
        config::auto_compaction(call.core),
        current.auto_compaction_disabled,
    ) {
        (true, false) => "commands/auto-compact/on",
        (true, true) => "commands/auto-compact/off-session",
        (false, false) => "commands/auto-compact/off-global",
        (false, true) => "commands/auto-compact/off-both",
    };
    Ok(Ran {
        events,
        said: Said::plain(key),
    })
}
