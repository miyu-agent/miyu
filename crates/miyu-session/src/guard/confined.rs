//! 只碰得到自己工作区的会话（施工 5-12，`11-权限与沙盒.md` 第三节「外部身份」，2026-10-11 项目主人定）：`session.created`
//! 写了 `confined` 的场所会话（群会话、陌生人的私聊）。文件类工具要碰的每一条都要在这一轮的工作区（或者加进来的目录）里，越过的一律
//! 拒（这些会话没人能确认，A11）；读数据根除外，凭据那几处和包住它们的目录照旧拒（施工 RD-1，2026-11-23 项目主人定，同沙盒）；命令要等沙盒把读也关进工作区（5-12 下）才放开，现在一律拒。主人本人的会话不限。
//! 这一轮由可信的人直接叫的（施工 SEC-9，内核交的 `trusted`）也不限，照级别判。
//!
//! 造的时候关掉了沙盒的场所会话派得了子代理（施工 VL-4，`agents.md` 第一条第 5 条）：开关后来开回来，不可信的那一轮派子代理、
//! 给自己派的子代理留言一律拒（[`steers_subagents`]），可信的照派。
//!
//! 拒绝时的三句不进策略快照，这种会话造、载入时读（同 `not-in-venue.txt`）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use miyu_fs::within;
use miyu_kernel::event::Said;
use miyu_kernel::id::JobId;
use miyu_kernel::template::{Template, TemplateError};
use miyu_kernel::tool::Worded;
use miyu_tool::{SEND_MESSAGE, is_subagent};

/// 拒绝时写给她的三句。
pub(crate) struct Confined {
    /// 要碰的路径在工作区外面（`core/permissions/outside-workspace.txt`），字段 `path`。
    outside: Template,
    /// 这里还不能跑命令（`core/permissions/no-commands.txt`）。
    no_commands: String,
    /// 这一轮派不了子代理、也给它们留不了言（`core/permissions/no-subagents.txt`，施工 VL-4）。
    no_subagents: String,
}

impl Confined {
    /// 照出厂的三句造（[`miyu_store::resources::ResourceRoot::confined_texts`]）。
    ///
    /// # Errors
    ///
    /// 模板的写法坏了，或者要了 `path` 以外的字段。
    pub(crate) fn new(
        outside: &str,
        no_commands: String,
        no_subagents: String,
    ) -> Result<Confined, TemplateError> {
        let outside = Template::parse(outside)?;
        outside.render(&BTreeMap::from([("path", "")]))?;
        Ok(Confined {
            outside,
            no_commands,
            no_subagents,
        })
    }

    /// 真实位置 `real` 碰得到：在工作区 `workspace`、加进来的目录 `dirs` 里（都是真实位置）。
    pub(crate) fn inside(&self, real: &Path, workspace: &Path, dirs: &[PathBuf]) -> bool {
        within(real, workspace) || dirs.iter().any(|dir| within(real, dir))
    }

    /// 读真实位置 `real` 碰不到凭据（施工 RD-1）：不在 `secrets` 哪一处里面，也不包住哪一处（从包住的目录往下搜会走进去）。
    pub(crate) fn clear(&self, real: &Path, secrets: &[PathBuf]) -> bool {
        !secrets
            .iter()
            .any(|secret| within(real, secret) || within(secret, real))
    }

    /// `path` 在工作区外面。说法是 `core/permissions/outside-workspace`。
    pub(crate) fn outside(&self, path: &str) -> Worded {
        let text = self
            .outside
            .render(&BTreeMap::from([("path", path)]))
            .unwrap_or_default();
        Worded {
            text,
            said: Some(Said::new("core/permissions/outside-workspace").with("path", path)),
        }
    }

    /// 这里还不能跑命令。说法是 `core/permissions/no-commands`。
    pub(crate) fn no_commands(&self) -> Worded {
        Worded {
            text: self.no_commands.clone(),
            said: Some(Said::new("core/permissions/no-commands")),
        }
    }

    /// 这一轮派不了子代理、也给它们留不了言（施工 VL-4）。说法是 `core/permissions/no-subagents`。
    pub(crate) fn no_subagents(&self) -> Worded {
        Worded {
            text: self.no_subagents.clone(),
            said: Some(Said::new("core/permissions/no-subagents")),
        }
    }
}

/// 调用 `name`（参数 `args`）碰的是子代理（施工 VL-4）：派子代理，或者给自己派的子代理留言（`send_message` 的 `to` 是任务编号
/// 的写法）。给父会话、给别的会话留言不算：子会话自己一直照派出去那一刻的开关跑，别的会话这种会话本来发不了。参数读不出
/// `to` 的不算，照工具自己的说法拒。
pub(crate) fn steers_subagents(name: &str, args: &str) -> bool {
    if is_subagent(name) {
        return true;
    }
    name == SEND_MESSAGE
        && serde_json::from_str::<serde_json::Value>(args)
            .ok()
            .and_then(|args| args.get("to")?.as_str().map(str::to_string))
            .is_some_and(|to| JobId::parse(&to).is_ok())
}
