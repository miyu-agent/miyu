//! 给人看的字：每一种结果两种语言都说得出，没成的照报错写。

use super::*;

#[test]
fn every_outcome_reads_in_both_languages() {
    use crate::language::Language;
    let all = [
        Said::PackageManager(Channel::Aur, "paru -Syu"),
        Said::PackageManager(Channel::Aur, "yay -Syu"),
        Said::PackageManager(Channel::Brew, "brew upgrade"),
        Said::Unmarked(crate::upgrade::download_page()),
        Said::BadMarker(PathBuf::from("/x/install.toml"), "no channel".to_string()),
        Said::NoKeys,
        Said::UnknownSystem(crate::upgrade::download_page()),
        Said::Net(NetError::Offline("dns".to_string())),
        Said::Net(NetError::Status(429)),
        Said::Net(NetError::Status(500)),
        Said::BadFeed("https://github.com/miyu-agent/miyu/releases.atom".to_string()),
        Said::NoRelease,
        Said::OnlyPre,
        Said::UpToDate("1.0.0".to_string()),
        Said::Cancelled,
        Said::Unconfirmed,
        Said::MissingAsset("SHA256SUMS".to_string()),
        Said::BadSignature("x".to_string()),
        Said::BadSums("x".to_string()),
        Said::HashMismatch("a.tar.gz".to_string()),
        Said::BadPackage(vec!["miyu-tui".to_string()]),
        Said::WrongVersion {
            expected: "miyu 1.0.0".to_string(),
            said: "miyu 0.9.0".to_string(),
        },
        Said::NotWritable(PathBuf::from("/usr/lib/miyu")),
        Said::Failed("move-old".to_string(), "busy".to_string()),
        Said::Upgraded {
            from: "0.9.0".to_string(),
            to: "1.0.0".to_string(),
            left: Some(PathBuf::from("/x/releases/0.8.0")),
        },
        Said::FlatLayout,
        Said::NoRollback,
        Said::NoPrevious("0.9.0".to_string()),
        Said::RolledBack {
            from: "1.0.0".to_string(),
            to: "0.9.0".to_string(),
        },
        Said::NoPackages,
        Said::NeedsRoot("sudo /usr/bin/apt-get install -y /tmp/x.deb".to_string()),
        Said::AuthCancelled,
        Said::AuthFailed,
        Said::Installed {
            from: "0.9.0".to_string(),
            to: "1.0.0".to_string(),
            packages: vec!["miyu-agent-desktop".to_string()],
        },
        Said::Checked(Checked {
            current: "0.9.0".to_string(),
            latest: Some("1.0.0".to_string()),
            channel: None,
            command: None,
            json: false,
        }),
        Said::Checked(Checked {
            current: "1.0.0".to_string(),
            latest: None,
            channel: Some(Channel::Deb),
            command: Some("miyu upgrade"),
            json: false,
        }),
    ];
    for language in [Language::Chinese, Language::English] {
        for said in &all {
            let lines = language.upgrade(said);
            assert!(
                !lines.is_empty() && lines.iter().all(|line| !line.trim().is_empty()),
                "{said:?}"
            );
            if said.code() != 0 && !matches!(said, Said::Cancelled) {
                assert!(lines[0].starts_with("miyu: "), "没成的照报错写：{lines:?}");
            }
        }
        assert!(
            language
                .upgrade(&Said::PackageManager(Channel::Aur, "yay -Syu"))
                .iter()
                .any(|l| l.contains("yay -Syu"))
        );
        assert!(
            language
                .upgrade(&Said::PackageManager(Channel::Brew, "brew upgrade"))
                .iter()
                .any(|l| l.contains("brew upgrade"))
        );
        let status = language.upgrade(&Said::Net(NetError::Status(429)));
        assert!(
            status.iter().any(|l| l.contains("HTTP 429"))
                && !status.iter().any(|l| l.contains("60")),
            "照状态码说，不再提匿名额度：{status:?}"
        );
        assert!(
            language
                .upgrade(&Said::Upgraded {
                    from: "0.9.0".into(),
                    to: "1.0.0".into(),
                    left: None,
                })
                .iter()
                .any(|l| l.contains("miyu core stop"))
        );
        assert!(
            language
                .upgrade_question("0.9.0", "1.0.0")
                .ends_with("[Y/n] ")
        );
        for step in [
            Step::Downloading("a.tar.gz".into()),
            Step::Checking,
            Step::Replacing,
        ] {
            assert!(!language.upgrade_step(&step).is_empty());
        }
    }
}

/// 施工 UP-8：升好了提示能回退；回退好了说从哪到哪、怎么重启；删不掉的旧版说一句。
#[test]
fn upgrades_and_rollbacks_say_how_to_go_on() {
    use crate::language::Language;
    for language in [Language::Chinese, Language::English] {
        let upgraded = language
            .upgrade(&Said::Upgraded {
                from: "0.9.0".into(),
                to: "1.0.0".into(),
                left: Some(PathBuf::from("/x/releases/0.8.0")),
            })
            .join("\n");
        assert!(upgraded.contains("miyu upgrade --rollback"), "{upgraded}");
        assert!(upgraded.contains("/x/releases/0.8.0"), "{upgraded}");
        let back = language
            .upgrade(&Said::RolledBack {
                from: "1.0.0".into(),
                to: "0.9.0".into(),
            })
            .join("\n");
        assert!(
            back.contains("1.0.0 → 0.9.0") && back.contains("miyu core stop"),
            "{back}"
        );
    }
}

/// 没有这种系统的发行包时说该怎么办（施工 WN-1）：发行包有哪几种，别的系统去发行页拿源码。
#[test]
fn an_unknown_system_is_told_what_to_do() {
    use crate::language::Language;
    let page = crate::upgrade::download_page();
    for (language, hint) in [(Language::Chinese, "提示："), (Language::English, "hint: ")] {
        let lines = language.upgrade(&Said::UnknownSystem(page.clone()));
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines[1].starts_with(hint) && lines[1].contains(&page),
            "{lines:?}"
        );
    }
}

/// 系统包装完（施工 UP-6，2026-11-30 项目主人定 D-2）：不停核心、不停网页服务，说怎么重启；装了网页的连网页服务一起说。
#[test]
fn after_installing_it_says_how_to_restart() {
    use crate::language::Language;
    let installed = |packages: &[&str]| Said::Installed {
        from: "0.9.0".to_string(),
        to: "1.0.0".to_string(),
        packages: packages.iter().map(|one| (*one).to_string()).collect(),
    };
    for language in [Language::Chinese, Language::English] {
        let desktop = language
            .upgrade(&installed(&["miyu-agent-desktop"]))
            .join("\n");
        assert!(
            desktop.contains("miyu core stop") && desktop.contains("miyu web stop"),
            "{desktop}"
        );
        let terminal = language
            .upgrade(&installed(&["miyu-core", "miyu-tui", "miyu-agent"]))
            .join("\n");
        assert!(
            terminal.contains("miyu core stop") && !terminal.contains("miyu web stop"),
            "{terminal}"
        );
        let sudo = language
            .upgrade(&Said::NeedsRoot(
                "sudo /usr/bin/pacman -U --noconfirm /tmp/a".to_string(),
            ))
            .join("\n");
        assert!(
            sudo.contains("sudo /usr/bin/pacman -U --noconfirm /tmp/a"),
            "{sudo}"
        );
    }
}
