//! 标记的几种写法和写错（原来在 `plan/tests.rs`，施工 UP-6 挪过来、加 `bundle` 和系统包的三种）。

use super::*;

fn marker(channel: Channel, bundle: Bundle) -> Result<Marker, String> {
    Ok(Marker { channel, bundle })
}

#[test]
fn the_marker_names_who_installed_it() {
    assert_eq!(
        read("channel = \"script\"\n"),
        marker(Channel::Script, Bundle::Agent),
        "没写 bundle 的是终端版"
    );
    assert_eq!(
        read("# 安装脚本写的\nchannel = \"aur\"  # 包管理器\n"),
        marker(Channel::Aur, Bundle::Agent)
    );
    assert_eq!(
        read("version = 1\nchannel=\"brew\""),
        marker(Channel::Brew, Bundle::Agent)
    );
    assert_eq!(
        read("channel = \"script\"\nbundle = \"core\"\n"),
        marker(Channel::Script, Bundle::Core)
    );
    for (name, channel) in [
        ("deb", Channel::Deb),
        ("rpm", Channel::Rpm),
        ("pacman", Channel::Pacman),
    ] {
        assert_eq!(
            read(&format!("channel = \"{name}\"\n")),
            marker(channel, Bundle::Agent)
        );
        assert_eq!(channel.as_str(), name);
        assert!(channel.upgrades_itself());
        assert_eq!(channel.command(&|_| true), "miyu upgrade");
    }
    for (text, said) in [
        ("", "no channel"),
        ("other = \"x\"\n", "no channel"),
        ("bundle = \"core\"\n", "no channel"),
        ("channel = \"apt\"\n", "unknown channel `apt`"),
        (
            "channel = \"script\"\nbundle = \"web\"\n",
            "unknown bundle `web`",
        ),
        ("channel = script\n", "not a quoted string"),
        ("channel\n", "not `key = \"value\"`"),
    ] {
        let error = read(text).expect_err(text);
        assert!(error.contains(said), "{text:?} → {error}");
    }
}

/// 包管理器的只说命令，不自己升。
#[test]
fn package_managers_are_told_their_command() {
    let none = |_: &str| false;
    assert_eq!(Channel::Aur.command(&none), "paru -Syu");
    assert_eq!(
        Channel::Aur.command(&|path| path == "/usr/bin/yay"),
        "yay -Syu",
        "只有 yay 的说 yay"
    );
    assert_eq!(
        Channel::Aur.command(&|path| path == "/usr/bin/paru" || path == "/usr/bin/yay"),
        "paru -Syu"
    );
    assert_eq!(Channel::Brew.command(&none), "brew upgrade");
    assert!(!Channel::Aur.upgrades_itself() && !Channel::Brew.upgrades_itself());
    assert!(Channel::Script.upgrades_itself());
}

/// 桌面版（施工 UP-7）：MSI 照标记；`.app` 里的照位置认，Homebrew 的 cask 目录在的是 cask。
#[test]
fn the_desktop_app_is_told_by_its_marker_or_its_place() {
    assert_eq!(
        read("channel = \"msi\"\n"),
        marker(Channel::Msi, Bundle::Agent)
    );
    assert!(Channel::Msi.upgrades_itself() && Channel::Dmg.upgrades_itself());
    assert!(!Channel::Cask.upgrades_itself());
    assert_eq!(
        Channel::Cask.command(&|_| false),
        "brew upgrade --cask miyu-agent-desktop"
    );
    let exe = std::path::Path::new("/Applications/Miyu.app/Contents/MacOS/miyu");
    assert_eq!(
        app_of(exe).as_deref(),
        Some(std::path::Path::new("/Applications/Miyu.app"))
    );
    assert_eq!(bundled(exe, &|_| false), Some(Channel::Dmg));
    assert_eq!(
        bundled(exe, &|dir| dir
            == "/opt/homebrew/Caskroom/miyu-agent-desktop"),
        Some(Channel::Cask)
    );
    for elsewhere in [
        "/usr/lib/miyu/miyu",
        "/Applications/Miyu/Contents/MacOS/miyu",
        "/Applications/Miyu.app/Contents/Resources/miyu",
        "miyu",
    ] {
        assert_eq!(
            bundled(std::path::Path::new(elsewhere), &|_| true),
            None,
            "{elsewhere}"
        );
    }
}
