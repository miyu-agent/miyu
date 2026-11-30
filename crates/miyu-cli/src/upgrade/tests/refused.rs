//! 每一种停下的地方：验不过、清单不对、新版不全或报错版本、没写权限、对换中途出错、没有这种系统。都不碰装着的那一份。

use super::*;

#[test]
fn anything_that_does_not_verify_stops_and_leaves_the_install() {
    let other = sign::generate().unwrap();
    type Spoil = fn(&mut Setup, &sign::Generated);
    /// 一种弄坏法：名字、怎么弄坏、该停在哪。
    type Case = (&'static str, Spoil, fn(&Said) -> bool);
    let cases: [Case; 5] = [
        (
            "nosig",
            |s, _| s.answer("SHA256SUMS.sig", Err(NetError::Status(404))),
            |said| *said == Said::MissingAsset("SHA256SUMS.sig".to_string()),
        ),
        (
            "noarchive",
            |s, _| s.answer(".tar.gz", Err(NetError::Status(404))),
            |said| *said == Said::MissingAsset(format!("miyu-1.0.0-{TARGET}.tar.gz")),
        ),
        (
            "otherkey",
            |s, other| {
                let sums = s.body("/SHA256SUMS");
                let signed = sign::sign(&sums, &other.secret).unwrap();
                s.answer("SHA256SUMS.sig", Ok(serde_json::to_vec(&signed).unwrap()));
            },
            |said| matches!(said, Said::BadSignature(_)),
        ),
        (
            "tampered",
            |s, _| {
                let mut sums = s.body("/SHA256SUMS");
                sums[0] = if sums[0] == b'a' { b'b' } else { b'a' };
                s.answer("/SHA256SUMS", Ok(sums));
            },
            |said| matches!(said, Said::BadSignature(_)),
        ),
        (
            "archive",
            |s, _| {
                let mut bytes = s.body(".tar.gz");
                bytes.push(0);
                s.answer(".tar.gz", Ok(bytes));
            },
            |said| matches!(said, Said::HashMismatch(_)),
        ),
    ];
    for (name, spoil, expected) in cases {
        let mut setup = Setup::new(name, "1.0.0");
        spoil(&mut setup, &other);
        let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
        assert!(expected(&said), "{name}：{said:?}");
        assert_eq!(said.code(), 1);
        untouched(&setup);
    }
}

#[test]
fn a_signed_list_without_our_archive_or_badly_written_is_refused() {
    let made = sign::generate().unwrap();
    for (sums, expected) in [
        (
            format!("{}  miyu-1.0.0-macos-aarch64.tar.gz\n", "0".repeat(64)),
            Said::MissingAsset(format!("SHA256SUMS: miyu-1.0.0-{TARGET}.tar.gz")),
        ),
        (
            "oops\n".to_string(),
            Said::BadSums("line 1: not `<sha256>  <file>`".to_string()),
        ),
    ] {
        let mut setup = Setup::new("signedsums", "1.0.0");
        setup.keys = vec![sign::PublicKey::from_base64(&made.public).unwrap()];
        let signed = sign::sign(sums.as_bytes(), &made.secret).unwrap();
        setup.answer("/SHA256SUMS", Ok(sums.into_bytes()));
        setup.answer("SHA256SUMS.sig", Ok(serde_json::to_vec(&signed).unwrap()));
        let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
        assert_eq!(said, expected);
        untouched(&setup);
    }
}

#[test]
fn a_new_version_that_is_incomplete_or_says_another_version_is_not_put_in() {
    let setup = Setup::new("version", "1.0.0");
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 0.9.9", Answer::Yes);
    assert_eq!(
        said,
        Said::WrongVersion {
            expected: "miyu 1.0.0".to_string(),
            said: "miyu 0.9.9".to_string()
        }
    );
    untouched(&setup);

    let mut setup = Setup::new("incomplete", "1.0.0");
    let partial = new_version(&setup.scratch, &format!("partial/miyu-1.0.0-{TARGET}"));
    fs::remove_file(partial.join("miyu-tui")).unwrap();
    let bytes = tar_gz(&partial, &format!("miyu-1.0.0-{TARGET}"));
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let made = sign::generate().unwrap();
    setup.keys = vec![sign::PublicKey::from_base64(&made.public).unwrap()];
    let sums = format!("{hash}  miyu-1.0.0-{TARGET}.tar.gz\n");
    let signed = sign::sign(sums.as_bytes(), &made.secret).unwrap();
    setup.answer(".tar.gz", Ok(bytes));
    setup.answer("/SHA256SUMS", Ok(sums.into_bytes()));
    setup.answer("SHA256SUMS.sig", Ok(serde_json::to_vec(&signed).unwrap()));
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
    assert_eq!(said, Said::BadPackage(vec!["miyu-tui".to_string()]));
    untouched(&setup);
}

#[cfg(unix)]
#[test]
fn an_install_it_cannot_write_is_said_and_not_forced() {
    use std::os::unix::fs::PermissionsExt;
    let setup = Setup::new("readonly", "1.0.0");
    let shelf = setup.dir.join("releases");
    fs::set_permissions(&shelf, fs::Permissions::from_mode(0o555)).unwrap();
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
    fs::set_permissions(&shelf, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(said, Said::NotWritable(shelf));
    untouched(&setup);
}

/// 施工 UP-8：`current` 换不过去的，什么都不动：还指着 0.9.0，新放的 1.0.0 删掉。
#[test]
fn a_current_that_cannot_be_switched_keeps_the_installed_version() {
    let setup = Setup::new("pointfail", "1.0.0");
    let reported = "miyu 1.0.0".to_string();
    let version_of = move |_: &Path| Ok(reported.clone());
    let mut ask = |_: &Version, _: &Version| Answer::Yes;
    let mut step = |_: Step| {};
    let mut rename = |from: &Path, to: &Path| fs::rename(from, to);
    let mut point = |_: &Path, _: &str| -> io::Result<()> { Err(io::Error::other("busy")) };
    let mut world = World {
        exe: setup.exe.clone(),
        net: &setup.net,
        keys: setup.keys.clone(),
        target: Some(TARGET),
        exe_suffix: "",
        current: Version::parse("0.9.0").unwrap(),
        version_of: &version_of,
        ask: &mut ask,
        step: &mut step,
        rename: &mut rename,
        point: &mut point,
        host: &NoHost,
        temp: setup.scratch.0.clone(),
        language: crate::language::Language::English,
    };
    let said = flow::run(&plain(), &mut world);
    assert_eq!(
        said,
        Said::Failed("current".to_string(), "busy".to_string())
    );
    untouched(&setup);
}

/// 施工 UP-8：rc.5 的安装脚本平铺在顶层（程序不在 `releases/<版本>/` 里）的不升、不回退，请重跑安装脚本；`--rollback` 只给安装脚本装的。
#[test]
fn a_flat_install_and_other_channels_are_told_what_to_do() {
    let setup = Setup::new("flat", "1.0.0");
    let flat = setup.scratch.put("install/miyu", "old flat");
    let mut setup = setup;
    setup.exe = flat;
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0", Answer::Yes);
    assert_eq!(said, Said::FlatLayout);
    assert!(setup.net.asked.borrow().is_empty(), "上网之前停");
    let rollback = Upgrade {
        rollback: true,
        ..plain()
    };
    let (said, _, _) = run(&setup, rollback.clone(), "0.9.0", "", Answer::No);
    assert_eq!(said, Said::FlatLayout);
    setup
        .scratch
        .put("install/install.toml", "channel = \"aur\"\n");
    let (said, _, _) = run(&setup, rollback, "0.9.0", "", Answer::No);
    assert_eq!(said, Said::NoRollback);
    assert_eq!(said.code(), 1);
}

#[test]
fn an_unknown_system_stops_before_the_network() {
    let setup = Setup::new("system", "1.0.0");
    let version_of = |_: &Path| Ok("miyu 1.0.0".to_string());
    let mut ask = |_: &Version, _: &Version| Answer::Yes;
    let mut step = |_: Step| {};
    let mut rename = |from: &Path, to: &Path| fs::rename(from, to);
    let mut point = |top: &Path, version: &str| crate::upgrade::releases::point(top, version);
    let mut world = World {
        exe: setup.exe.clone(),
        net: &setup.net,
        keys: setup.keys.clone(),
        target: None,
        exe_suffix: "",
        current: Version::parse("0.9.0").unwrap(),
        version_of: &version_of,
        ask: &mut ask,
        step: &mut step,
        rename: &mut rename,
        point: &mut point,
        host: &NoHost,
        temp: setup.scratch.0.clone(),
        language: crate::language::Language::English,
    };
    assert_eq!(
        flow::run(&plain(), &mut world),
        Said::UnknownSystem(crate::upgrade::download_page())
    );
    assert!(setup.net.asked.borrow().is_empty());
}

#[test]
fn without_a_stable_release_the_hint_says_pre_and_with_nothing_it_says_none() {
    let mut setup = Setup::new("onlypre", "1.0.0-rc.1");
    setup.tags(&["v1.0.0-rc.1"]);
    let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0-rc.1", Answer::Yes);
    assert_eq!(said, Said::OnlyPre);
    assert_eq!(said.code(), 1);
    assert!(
        !setup.asked_for("rc.1/"),
        "没加 --prerelease 的不下预发布的文件"
    );
    // 一个 entry 都没有的订阅、标签都不是 `v<版本>` 的订阅：没有能用的。
    for tags in [&[][..], &["nightly", "models-2026"][..]] {
        setup.tags(tags);
        let (said, _, _) = run(&setup, plain(), "0.9.0", "miyu 1.0.0-rc.1", Answer::Yes);
        assert_eq!(said, Said::NoRelease, "{tags:?}");
    }
    untouched(&setup);
}
