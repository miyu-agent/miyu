//! 安装标记 `install.toml`（`internal/blueprint/cli/upgrade.md`「安装标记」）：程序真实位置旁边，写谁装的（`channel`），安装脚本
//! 装的另写装的是哪一份（`bundle`，施工 UP-6）。不认识的键跳过：老程序读到新加的键不出错。

/// 标记文件的名字：在程序真实位置的旁边。
pub(crate) const MARKER: &str = "install.toml";

/// 谁装的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Channel {
    /// 安装脚本装在家目录的：`miyu upgrade` 自己下载、核对、换。
    Script,
    /// AUR 的包装的：照包管理器升。
    Aur,
    /// Homebrew 的配方装的：照包管理器升。
    Brew,
    /// 发行版里的 `.deb` 装的（施工 UP-6）：下载同名的新版，经 `pkexec` 交给 `apt-get`。
    Deb,
    /// 发行版里的 `.rpm` 装的（施工 UP-6）：交给 `dnf`、`zypper`，都没有的交给 `rpm -U`。
    Rpm,
    /// 发行版里的 `.pkg.tar.zst` 装的（施工 UP-6）：交给 `pacman -U`。
    Pacman,
}

impl Channel {
    /// 标记里的写法，`--check --format json` 的 `channel` 也照它。
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Channel::Script => "script",
            Channel::Aur => "aur",
            Channel::Brew => "brew",
            Channel::Deb => "deb",
            Channel::Rpm => "rpm",
            Channel::Pacman => "pacman",
        }
    }

    /// `miyu upgrade` 自己升得了：安装脚本的、发行版里的系统包；AUR、Homebrew 的只说命令。
    pub(crate) fn upgrades_itself(self) -> bool {
        !matches!(self, Channel::Aur | Channel::Brew)
    }

    /// 要人敲的那条命令：自己升得了的是 `miyu upgrade`，包管理器的是它的升级命令（升整套，不猜装了哪几个包）。
    pub(crate) fn command(self) -> &'static str {
        match self {
            Channel::Aur => "paru -Syu",
            Channel::Brew => "brew upgrade",
            _ => "miyu upgrade",
        }
    }
}

/// 安装脚本装的是哪一份（施工 UP-6）：照它挑压缩包。没写的是终端版（这一版以前的安装脚本只装终端版）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Bundle {
    /// 终端版：核心加终端，压缩包 `miyu-<版本>-<系统>`。
    #[default]
    Agent,
    /// 只有核心：压缩包 `miyu-core-<版本>-<系统>`。
    Core,
}

/// 读出来的标记。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Marker {
    /// 谁装的。
    pub(crate) channel: Channel,
    /// 装的是哪一份：只对安装脚本装的有意义。
    pub(crate) bundle: Bundle,
}

/// 照标记文件的内容认：`channel = "…"`（必须有），`bundle = "agent" | "core"`（可以没有），`#` 起的是注释，别的键跳过。读不懂、
/// 没写 `channel`、写的不认识的交回原因。
pub(crate) fn read(text: &str) -> Result<Marker, String> {
    let mut channel = None;
    let mut bundle = Bundle::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("not `key = \"value\"`: {line}"));
        };
        let key = key.trim();
        if key != "channel" && key != "bundle" {
            continue;
        }
        let value = value.trim();
        let quoted = value.len() >= 2 && value.starts_with('"') && value.ends_with('"');
        if !quoted {
            return Err(format!("{key} is not a quoted string: {value}"));
        }
        let value = &value[1..value.len() - 1];
        match key {
            "channel" => channel = Some(channel_named(value)?),
            _ => bundle = bundle_named(value)?,
        }
    }
    let channel = channel.ok_or_else(|| "no channel".to_string())?;
    Ok(Marker { channel, bundle })
}

/// `channel` 的值。
fn channel_named(value: &str) -> Result<Channel, String> {
    Ok(match value {
        "script" => Channel::Script,
        "aur" => Channel::Aur,
        "brew" => Channel::Brew,
        "deb" => Channel::Deb,
        "rpm" => Channel::Rpm,
        "pacman" => Channel::Pacman,
        other => return Err(format!("unknown channel `{other}`")),
    })
}

/// `bundle` 的值。
fn bundle_named(value: &str) -> Result<Bundle, String> {
    match value {
        "agent" => Ok(Bundle::Agent),
        "core" => Ok(Bundle::Core),
        other => Err(format!("unknown bundle `{other}`")),
    }
}

#[cfg(test)]
mod tests;
