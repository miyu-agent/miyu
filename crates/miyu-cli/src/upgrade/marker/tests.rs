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
        assert_eq!(channel.command(), "miyu upgrade");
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
    assert_eq!(Channel::Aur.command(), "paru -Syu");
    assert_eq!(Channel::Brew.command(), "brew upgrade");
    assert!(!Channel::Aur.upgrades_itself() && !Channel::Brew.upgrades_itself());
    assert!(Channel::Script.upgrades_itself());
}
