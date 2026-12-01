//! `shell` 照命令的字面认毁灭性的命令（施工 5-17，`miyu_policy::hazard`，`internal/blueprint/tools/shell.md`「高危」；施工 HZ-1 从
//! `shell.rs` 挪出来）：报给权限策略，不进 `run`。认出来的交拒的那一句（施工 SEC-8 起没有问人的那几种）。

use std::path::Path;

use miyu_kernel::tool::Worded;
use miyu_policy::hazard::{Kind, Places, assess, assess_powershell};
use miyu_tool::Call;

use super::{Args, Shell};
use crate::common::said;
use crate::load::say;

mod users;

impl Shell {
    /// 这次调用认出来的毁灭性命令，拒的那一句：家目录、数据根照这次调用带的，工作目录照家目录换成绝对路径，`~名字` 照这台
    /// 机器上的用户接（施工 SEC-8，`users.rs`）。bash、zsh 的照 POSIX 的写法认，PowerShell 的照它自己的写法认（施工 WN-1）。
    pub(super) fn assessed(&self, call: &Call) -> Option<Worded> {
        let args = serde_json::from_str::<Args>(&call.args).ok()?;
        let home = call
            .home
            .as_deref()
            .map(|home| home.to_string_lossy().into_owned());
        let cwd = miyu_fs::resolve(Path::new("/"), call.home.as_deref(), &call.cwd).map_or_else(
            |_| call.cwd.clone(),
            |cwd| cwd.to_string_lossy().into_owned(),
        );
        let data_root = call
            .data_root
            .as_deref()
            .map(|root| root.to_string_lossy().into_owned())
            .unwrap_or_default();
        let users = users::users(&args.command, home.as_deref());
        let users: Vec<(&str, &str)> = users
            .iter()
            .map(|(name, home)| (name.as_str(), home.as_str()))
            .collect();
        let places = Places {
            cwd: &cwd,
            home: home.as_deref(),
            users: &users,
            data_root: &data_root,
        };
        let kind = match self.program.kind.posix() {
            true => assess(&args.command, &places),
            false => assess_powershell(&args.command, &places),
        }?;
        Some(self.refusal(kind))
    }

    /// 拒 `kind` 的时候写给她的一句，连同给人看的说法 `shell/hazard-<种类>`。
    ///
    /// # Panics
    ///
    /// 实际不会：读资源时每一种都读了它那一句（[`Shell::load`]）。
    fn refusal(&self, kind: Kind) -> Worded {
        let (_, reason) = self
            .texts
            .reasons
            .iter()
            .find(|(known, _)| *known == kind)
            .expect("每一种都读了它那一句");
        Worded {
            text: say(
                &self.texts.hazard,
                &[("reason", say(reason, &[]).trim_end())],
            ),
            said: Some(said(&format!("shell/hazard-{}", kind.code()))),
        }
    }
}
