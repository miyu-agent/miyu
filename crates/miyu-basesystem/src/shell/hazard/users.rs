//! 这台机器上的用户和家目录（施工 SEC-8）：判毁灭性的命令时 `~名字` 照它接（`miyu_policy::hazard::Places::users`）。当前用户
//! （`USER`，没有的照 `LOGNAME`）照这次调用带的家目录；别的照 `/etc/passwd`，读不到的没有（没有这个用户的，shell 不展开 `~名字`，
//! 规则照字面判）。只在命令里有 `~` 时才读。Windows 上 PowerShell、cmd 都没有 `~名字` 这种写法，空的。
//!
//! 没管的：macOS 上普通用户不在 `/etc/passwd` 里（在目录服务里），别的普通用户的 `~名字` 认不出，照字面判；当前用户、`root`
//! 认得出。

/// 命令 `command` 里可能用到的用户：名字和家目录。当前用户的家目录是 `home`。
pub(super) fn users(command: &str, home: Option<&str>) -> Vec<(String, String)> {
    if cfg!(windows) || !command.contains('~') {
        return Vec::new();
    }
    let mut users: Vec<(String, String)> = Vec::new();
    let current = ["USER", "LOGNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
    if let (Some(name), Some(home)) = (current, home) {
        users.push((name, home.to_string()));
    }
    let listed = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    for (name, home) in passwd(&listed) {
        if !users.iter().any(|(known, _)| *known == name) {
            users.push((name, home));
        }
    }
    users
}

/// `/etc/passwd` 的每一行：`名字:密码:uid:gid:说明:家目录:shell`，交回名字和家目录。注释、空行、NIS 的 `+`、`-` 那几行、家目录
/// 不是绝对路径的不要。
fn passwd(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|line| !line.starts_with(['#', '+', '-']))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let (name, home) = (*fields.first()?, *fields.get(5)?);
            (!name.is_empty() && home.starts_with('/'))
                .then(|| (name.to_string(), home.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests;
