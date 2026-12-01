//! 安装标记 `install.toml`（`internal/blueprint/cli/upgrade.md`「安装标记」）：程序真实位置旁边，写谁装的（`channel`），安装脚本
//! 装的另写装的是哪一份（`bundle`，施工 UP-6）。不认识的键跳过：老程序读到新加的键不出错。

/// AUR 助手装在哪：Arch 的包都放 `/usr/bin`。
const PARU: &str = "/usr/bin/paru";
const YAY: &str = "/usr/bin/yay";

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
    /// 桌面版的 MSI 装的（施工 UP-7，托盘 AP-25 在 `miyu.exe` 旁边放的标记）：下载新的 MSI，交给 `msiexec`。
    Msi,
    /// 桌面版的 dmg 拖进去的（施工 UP-7）：没有标记，程序在 `*.app/Contents/MacOS/` 里；下载新的 dmg，换掉整个 `.app`。
    Dmg,
    /// Homebrew 的 cask 装的桌面版（施工 UP-7）：同 dmg 的样子，另有 `Caskroom/miyu-agent-desktop`；照包管理器升。
    Cask,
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
            Channel::Msi => "msi",
            Channel::Dmg => "dmg",
            Channel::Cask => "cask",
        }
    }

    /// `miyu upgrade` 自己升得了：安装脚本的、发行版里的系统包、桌面版的 MSI 和 dmg；AUR、Homebrew 的只说命令。
    pub(crate) fn upgrades_itself(self) -> bool {
        !matches!(self, Channel::Aur | Channel::Brew | Channel::Cask)
    }

    /// 要人敲的那条命令：自己升得了的是 `miyu upgrade`，包管理器的是它的升级命令（升整套，不猜装了哪几个包）。AUR 的照这台机器
    /// 上有的助手说（`has` 问这个程序在不在）：只有 yay 的说 yay，别的（有 paru 的、都没有的）说 paru。
    pub(crate) fn command(self, has: &dyn Fn(&str) -> bool) -> &'static str {
        match self {
            Channel::Aur if !has(PARU) && has(YAY) => "yay -Syu",
            Channel::Aur => "paru -Syu",
            Channel::Brew => "brew upgrade",
            Channel::Cask => "brew upgrade --cask miyu-agent-desktop",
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
        "msi" => Channel::Msi,
        other => return Err(format!("unknown channel `{other}`")),
    })
}

/// Homebrew 放 cask 的地方（Apple 芯片、Intel 两种前缀）：有 `miyu-agent-desktop` 的是 cask 装的。
const CASKROOMS: [&str; 2] = [
    "/opt/homebrew/Caskroom/miyu-agent-desktop",
    "/usr/local/Caskroom/miyu-agent-desktop",
];

/// 没有标记时看程序在哪（施工 UP-7）：在 `<名字>.app/Contents/MacOS/` 里的是桌面版的 `.app`（不往签过名的包里放文件，照位置认）；
/// Homebrew 的 cask 目录在（`exists` 说在不在）的是 cask 装的，不然是 dmg 拖进去的。别的没有。
pub(crate) fn bundled(exe: &std::path::Path, exists: &dyn Fn(&str) -> bool) -> Option<Channel> {
    app_of(exe)?;
    Some(match CASKROOMS.iter().any(|dir| exists(dir)) {
        true => Channel::Cask,
        false => Channel::Dmg,
    })
}

/// 程序所在的 `.app`：`exe` 在 `<名字>.app/Contents/MacOS/` 里的交回那个 `.app`。
pub(crate) fn app_of(exe: &std::path::Path) -> Option<std::path::PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let named = |path: &std::path::Path, name: &str| path.file_name().is_some_and(|it| it == name);
    let is_app = app.extension().is_some_and(|ext| ext == "app");
    (named(macos, "MacOS") && named(contents, "Contents") && is_app).then(|| app.to_path_buf())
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
