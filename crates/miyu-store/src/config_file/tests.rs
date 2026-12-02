//! 读配置文件：没有的是空的；BOM 去掉、版本照整份字节；太大的不读；不是 UTF-8 的、读不了的报错；顺着链接读。写的临时文件不比原来的宽（施工 SEC-3）。

use std::fs;
use std::io;
use std::path::Path;

use super::*;
use crate::test_support::Scratch;

#[test]
fn a_missing_file_is_an_empty_layer() {
    let temp = Scratch::bare();
    assert!(matches!(read(&temp.path().join("config.toml")), Ok(None)));
}

#[test]
fn the_bom_is_dropped_but_counted_in_the_version() {
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "\u{FEFF}a = 1\r\n").unwrap();
    let read = read(&path).unwrap().unwrap();
    assert_eq!(read.text, "a = 1\r\n", "\\r\\n 照原样");
    assert_eq!(read.version, version("\u{FEFF}a = 1\r\n".as_bytes()));
    assert_ne!(read.version, version(b"a = 1\r\n"), "带 BOM 的字节算版本");
    assert!(read.version.starts_with("sha256:") && read.version.len() == 7 + 64);
    assert_eq!(
        version(b""),
        "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn a_file_over_one_mebibyte_is_not_read() {
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, vec![b'#'; usize::try_from(LIMIT).unwrap()]).unwrap();
    assert!(read(&path).unwrap().is_some(), "正好 1 MiB 的读");
    fs::write(&path, vec![b'#'; usize::try_from(LIMIT).unwrap() + 1]).unwrap();
    assert!(matches!(read(&path), Err(ReadError::TooBig)));
}

#[test]
fn bytes_that_are_not_utf8_are_refused() {
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, b"a = \"\xff\"\n").unwrap();
    assert!(matches!(read(&path), Err(ReadError::NotUtf8)));
}

#[test]
fn a_directory_is_unreadable() {
    let temp = Scratch::bare();
    let path = temp.path().join("config.toml");
    fs::create_dir_all(&path).unwrap();
    assert!(matches!(read(&path), Err(ReadError::Unreadable(_))));
}

#[cfg(unix)]
#[test]
fn a_link_is_followed_even_outside() {
    let temp = Scratch::bare();
    let elsewhere = temp.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("real.toml"), "a = 1\n").unwrap();
    let path = temp.path().join("config.toml");
    std::os::unix::fs::symlink(elsewhere.join("real.toml"), &path).unwrap();
    assert_eq!(read(&path).unwrap().unwrap().text, "a = 1\n");
}

// 写（施工 8-3）：顺着链接写、链接不动、绕圈报错、指向没有的新建；临时文件在本体旁边、崩在改名前原文件不变、这一瞬间有人
// 手改了就放弃；权限位留着；Windows 上开着的文件重试；BOM 照样加回。

/// 目录里除了 `keep` 以外还有没有别的文件：临时文件不该留下。
fn leftovers(dir: &Path, keep: &[&str]) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !keep.contains(&name.as_str()))
        .collect()
}

#[test]
fn a_new_file_is_written_and_its_directory_made() {
    let temp = Scratch::bare();
    let path = temp.path().join("sub").join("settings.toml");
    write(&path, b"a = 1\n", None).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"a = 1\n");
    assert_eq!(
        leftovers(path.parent().unwrap(), &["settings.toml"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_file_changed_since_it_was_read_is_not_written_over() {
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "a = 1\n").unwrap();
    let read = version(b"a = 1\n");
    write(&path, b"a = 2\n", Some(&read)).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"a = 2\n");
    assert!(
        matches!(
            write(&path, b"a = 3\n", Some(&read)),
            Err(WriteError::Changed)
        ),
        "上一次读的已经不是现在的了"
    );
    assert!(
        matches!(write(&path, b"a = 3\n", None), Err(WriteError::Changed)),
        "以为没有"
    );
    assert_eq!(fs::read(&path).unwrap(), b"a = 2\n");
    assert_eq!(
        leftovers(temp.path(), &["config.toml"]),
        Vec::<String>::new()
    );
}

#[test]
fn a_hand_edit_just_before_the_rename_wins_and_nothing_is_left_behind() {
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "a = 1\n").unwrap();
    let mut beside = None;
    let written = write_with(
        &path,
        b"a = 2\n",
        Some(&version(b"a = 1\n")),
        Mode::Keep,
        &mut |temp| {
            beside = Some(temp.to_path_buf());
            fs::write(&path, "a = 9\n")
        },
    );
    assert!(matches!(written, Err(WriteError::Changed)));
    assert_eq!(fs::read(&path).unwrap(), b"a = 9\n", "手改的留着");
    let beside = beside.unwrap();
    assert_eq!(beside.parent(), path.parent(), "临时文件在本体旁边");
    let name = beside.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with(".config.toml.") && name.ends_with(".tmp"),
        "{name}"
    );
    assert_eq!(
        leftovers(temp.path(), &["config.toml"]),
        Vec::<String>::new()
    );
}

/// 数据根里的（配置、密钥）临时文件建在 `run/` 里（施工 R3-1、FH-3）：Windows 沙盒挖开的是顶层，命令跑着时在顶层新建的不在禁止
/// 的里面；`run/` 整条禁。写完不留，本体照常换上。
#[test]
fn a_file_at_the_top_of_a_data_root_is_written_through_run() {
    let root = Scratch::new();
    fs::create_dir_all(root.path().join("run")).unwrap();
    let path = root.path().join("etc/private/secrets.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "a = 1\n").unwrap();
    let mut seen = None;
    write_with(
        &path,
        b"a = 2\n",
        Some(&version(b"a = 1\n")),
        Mode::Private,
        &mut |temp| {
            seen = Some(temp.to_path_buf());
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"a = 2\n");
    let seen = seen.unwrap();
    assert_eq!(seen.parent(), Some(root.path().join("run").as_path()));
    let name = seen.file_name().unwrap().to_string_lossy().into_owned();
    assert!(crate::durable::is_temp_name(&name), "{name}");
    assert_eq!(
        leftovers(path.parent().unwrap(), &["secrets.toml"]),
        Vec::<String>::new()
    );
    assert_eq!(
        leftovers(root.path(), &["etc", "run", crate::root::MARKER]),
        Vec::<String>::new()
    );
    assert_eq!(
        leftovers(&root.path().join("run"), &[]),
        Vec::<String>::new()
    );
}

/// 数据根里更深一层的（设计 55 的 `etc/private/`，施工 FH-2）：照样往上找到数据根、临时文件建在它的 `run/` 里，不留在旁边。
#[test]
fn a_file_deeper_in_a_data_root_is_written_through_run_too() {
    let root = Scratch::new();
    let dir = root.path().join("etc").join("private");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("secrets.toml");
    let mut seen = None;
    write_with(&path, b"a = 1\n", None, Mode::Private, &mut |temp| {
        seen = Some(temp.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"a = 1\n");
    assert_eq!(
        seen.unwrap().parent(),
        Some(root.path().join("run").as_path())
    );
    assert_eq!(leftovers(&dir, &["secrets.toml"]), Vec::<String>::new());
}

/// 数据根还没有 `run/` 的（核心还没起来过，命令行先写配置）：建上再写。
#[test]
fn a_missing_run_directory_is_made_for_the_temporary_file() {
    let root = Scratch::new();
    let path = root.path().join("etc/config.toml");
    write(&path, b"a = 1\n", None).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"a = 1\n");
    assert!(root.path().join("run").is_dir());
    assert_eq!(
        leftovers(&root.path().join("run"), &[]),
        Vec::<String>::new()
    );
}

#[test]
fn a_crash_before_the_rename_leaves_the_file_as_it_was() {
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "a = 1\n").unwrap();
    let written = write_with(
        &path,
        b"a = 2\n",
        Some(&version(b"a = 1\n")),
        Mode::Keep,
        &mut |_| Err(io::Error::other("崩了")),
    );
    assert!(matches!(written, Err(WriteError::Io(_))));
    assert_eq!(fs::read(&path).unwrap(), b"a = 1\n");
}

#[test]
fn the_bom_goes_back_on_and_is_remembered() {
    assert_eq!(bytes("a = 1\n", true), "\u{FEFF}a = 1\n".as_bytes());
    assert_eq!(bytes("a = 1\n", false), b"a = 1\n");
    assert!(text("\u{FEFF}a".as_bytes()).unwrap().bom);
    assert!(!text(b"a").unwrap().bom);
}

#[cfg(unix)]
#[test]
fn the_permission_bits_stay() {
    use std::os::unix::fs::PermissionsExt;
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "a = 1\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    write(&path, b"a = 2\n", Some(&version(b"a = 1\n"))).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[cfg(unix)]
#[test]
fn links_are_followed_and_left_alone() {
    let temp = Scratch::bare();
    let dotfiles = temp.path().join("dotfiles");
    let system = temp.path().join("system");
    fs::create_dir_all(&dotfiles).unwrap();
    fs::create_dir_all(&system).unwrap();
    fs::write(dotfiles.join("miyu.toml"), "a = 1\n").unwrap();
    let link = system.join("config.toml");
    std::os::unix::fs::symlink("../dotfiles/miyu.toml", &link).unwrap();
    write(&link, b"a = 2\n", Some(&version(b"a = 1\n"))).unwrap();
    assert_eq!(
        fs::read(dotfiles.join("miyu.toml")).unwrap(),
        b"a = 2\n",
        "写的是本体"
    );
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink(),
        "链接还是链接"
    );
    assert_eq!(
        fs::read_link(&link).unwrap(),
        Path::new("../dotfiles/miyu.toml")
    );
    assert_eq!(leftovers(&system, &["config.toml"]), Vec::<String>::new());
    assert_eq!(leftovers(&dotfiles, &["miyu.toml"]), Vec::<String>::new());

    let dangling = system.join("settings.toml");
    std::os::unix::fs::symlink(dotfiles.join("new.toml"), &dangling).unwrap();
    write(&dangling, b"b = 1\n", None).unwrap();
    assert_eq!(
        fs::read(dotfiles.join("new.toml")).unwrap(),
        b"b = 1\n",
        "指向没有的在那里新建"
    );

    let one = system.join("one.toml");
    let two = system.join("two.toml");
    std::os::unix::fs::symlink(&two, &one).unwrap();
    std::os::unix::fs::symlink(&one, &two).unwrap();
    assert!(
        matches!(write(&one, b"c = 1\n", None), Err(WriteError::Io(_))),
        "绕圈的报错"
    );
}

#[cfg(windows)]
#[test]
fn a_file_held_open_by_another_program_is_retried() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "a = 1\n").unwrap();
    // 只许别人读、不许删改名：像一个开着文件的编辑器。
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(30));
        drop(held);
    });
    write(&path, b"a = 2\n", Some(&version(b"a = 1\n"))).unwrap();
    release.join().unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"a = 2\n");
}

/// 写的时候盯着目录 `dir`：名字带 `marker` 的临时文件一出现就看它的权限位，交回看到的。写 `write` 一次没逮到的再写，
/// 最多 20 次（写得大，窗口有几十毫秒，一般头一次就逮到）。
#[cfg(unix)]
fn caught(dir: &std::path::Path, marker: &str, mut write: impl FnMut()) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    for _ in 0..20 {
        let done = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (dir, marker, done) = (dir.to_path_buf(), marker.to_string(), Arc::clone(&done));
            std::thread::spawn(move || {
                while !done.load(std::sync::atomic::Ordering::Relaxed) {
                    let Ok(entries) = fs::read_dir(&dir) else {
                        continue;
                    };
                    for entry in entries.flatten() {
                        if entry.file_name().to_string_lossy().contains(&marker)
                            && let Ok(metadata) = entry.metadata()
                        {
                            return Some(metadata.permissions().mode() & 0o777);
                        }
                    }
                }
                None
            })
        };
        write();
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(mode) = watcher.join().unwrap() {
            return mode;
        }
    }
    panic!("写了 20 次都没逮到临时文件");
}

/// 写的过程中临时文件不比原来的宽（施工 SEC-3，外部审计 L-2）：原来只有本人读得到的配置文件，临时文件建出来就是。
#[cfg(unix)]
#[test]
fn the_temporary_file_is_never_more_open_than_the_original() {
    use std::os::unix::fs::PermissionsExt;
    let temp = Scratch::bare();
    fs::create_dir_all(temp.path()).unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "a = 1\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let big = vec![b'#'; 64 << 20];
    let seen = caught(temp.path(), ".config.toml.", || {
        let now = version(&fs::read(&path).unwrap());
        write(&path, &big, Some(&now)).unwrap();
    });
    assert_eq!(seen & 0o077, 0, "临时文件建出来别人就读得到：{seen:o}");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn writing_a_config_file_forces_it_to_disk() {
    // 施工 IO-1：平常不强制写盘，改配置、改密钥、信任这几处（都经这里写）照旧强制写，回应到的时候文件已经在盘上。
    let scratch = Scratch::new();
    let path = scratch.path().join("etc").join("config.toml");
    write(&path, b"a = 1\n", None).unwrap();
    let real = fs::canonicalize(&path).unwrap();
    let forced = crate::testkit::forced_under(&path) + crate::testkit::forced_under(&real);
    assert!(forced >= 1, "写的这一份强制写了盘");
}
